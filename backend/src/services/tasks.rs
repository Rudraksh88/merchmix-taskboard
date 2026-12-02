//! Task creation, assignment, updates and the cached "my tasks" view.

use std::collections::HashSet;

use uuid::Uuid;

use crate::{
    auth::AuthUser,
    cache,
    db::{
        tasks::{self as task_db, NewTask, TaskChanges},
        users,
    },
    dto::{
        AssignTasksRequest, AssignTasksResponse, CreateTaskRequest, MyTasksResponse,
        MyTasksSnapshot, MyTasksSummary, MyTasksUser, TaskDto, UnassignTasksRequest,
        UpdateTaskRequest,
    },
    error::{AppError, AppResult},
    models::{TaskPriority, TaskStatus},
    services::validate,
    state::AppState,
};

pub const CREATE_FORBIDDEN: &str = "Only admins can create tasks";
pub const ASSIGN_FORBIDDEN: &str = "Only admins can assign tasks";
pub const UNASSIGN_FORBIDDEN: &str = "Only admins can unassign tasks";
pub const LIST_FORBIDDEN: &str = "Only admins can list all tasks";
pub const MAX_ASSIGN_BATCH: usize = 100;

pub async fn create(
    state: &AppState,
    actor: &AuthUser,
    req: CreateTaskRequest,
) -> AppResult<TaskDto> {
    actor.require_admin(CREATE_FORBIDDEN)?;
    let title = validate::title(&req.title)?;
    let description = req
        .description
        .as_deref()
        .map(validate::description)
        .transpose()?
        .flatten();

    let id = task_db::insert(
        &state.db,
        NewTask {
            title: &title,
            description: description.as_deref(),
            status: req.status.unwrap_or(TaskStatus::Todo),
            priority: req.priority.unwrap_or(TaskPriority::Medium),
            created_by_id: actor.id,
        },
    )
    .await?;
    load(state, id).await
}

pub async fn list_all(state: &AppState, actor: &AuthUser) -> AppResult<Vec<TaskDto>> {
    actor.require_admin(LIST_FORBIDDEN)?;
    Ok(task_db::list_all(&state.db).await?)
}

/// Assigns every listed task to one user, all or nothing, then invalidates the task
/// cache of the new assignee and of everyone who lost a task.
pub async fn assign(
    state: &AppState,
    actor: &AuthUser,
    req: AssignTasksRequest,
) -> AppResult<AssignTasksResponse> {
    actor.require_admin(ASSIGN_FORBIDDEN)?;
    let ids = normalize_task_ids(req.task_ids)?;

    let email = validate::email(&req.assignee_email)?;
    let assignee = users::find_by_email(&state.db, &email)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("User {email} not found")))?;

    let mut tx = state.db.begin().await?;
    let current = task_db::lock_for_assignment(&mut tx, &ids).await?;
    ensure_all_found(&ids, &current)?;
    task_db::assign(&mut tx, &ids, assignee.id).await?;
    tx.commit().await?;

    let affected: HashSet<Uuid> = previous_assignees(current).chain([assignee.id]).collect();
    state.cache.invalidate_my_tasks(affected).await;

    let tasks = task_db::list_by_ids(&state.db, &ids).await?;
    Ok(AssignTasksResponse {
        assignee: assignee.into(),
        tasks,
    })
}

/// Clears the assignee of every listed task, all or nothing, then invalidates the
/// task cache of everyone who lost a task. Already-unassigned tasks are left as is.
pub async fn unassign(
    state: &AppState,
    actor: &AuthUser,
    req: UnassignTasksRequest,
) -> AppResult<Vec<TaskDto>> {
    actor.require_admin(UNASSIGN_FORBIDDEN)?;
    let ids = normalize_task_ids(req.task_ids)?;

    let mut tx = state.db.begin().await?;
    let current = task_db::lock_for_assignment(&mut tx, &ids).await?;
    ensure_all_found(&ids, &current)?;
    task_db::unassign(&mut tx, &ids).await?;
    tx.commit().await?;

    let affected: HashSet<Uuid> = previous_assignees(current).collect();
    state.cache.invalidate_my_tasks(affected).await;

    Ok(task_db::list_by_ids(&state.db, &ids).await?)
}

/// Sorts and dedupes ids (sorted ids also give a consistent row-lock order) and
/// enforces the batch bounds.
fn normalize_task_ids(mut ids: Vec<Uuid>) -> AppResult<Vec<Uuid>> {
    ids.sort_unstable();
    ids.dedup();
    if ids.is_empty() {
        return Err(AppError::Validation(
            "task_ids must contain at least one task id".into(),
        ));
    }
    if ids.len() > MAX_ASSIGN_BATCH {
        return Err(AppError::Validation(format!(
            "task_ids may contain at most {MAX_ASSIGN_BATCH} ids"
        )));
    }
    Ok(ids)
}

/// `404` naming every requested id that does not exist.
fn ensure_all_found(ids: &[Uuid], locked: &[(Uuid, Option<Uuid>)]) -> AppResult<()> {
    if locked.len() == ids.len() {
        return Ok(());
    }
    let found: HashSet<Uuid> = locked.iter().map(|(id, _)| *id).collect();
    let missing: Vec<String> = ids
        .iter()
        .filter(|id| !found.contains(id))
        .map(Uuid::to_string)
        .collect();
    Err(AppError::NotFound(format!(
        "Task(s) not found: {}",
        missing.join(", ")
    )))
}

fn previous_assignees(locked: Vec<(Uuid, Option<Uuid>)>) -> impl Iterator<Item = Uuid> {
    locked.into_iter().filter_map(|(_, previous)| previous)
}

/// Admins may change any field of any task. Staff may only change the status of a
/// task assigned to them.
pub async fn update(
    state: &AppState,
    actor: &AuthUser,
    id: Uuid,
    req: UpdateTaskRequest,
) -> AppResult<TaskDto> {
    if req.is_empty() {
        return Err(AppError::Validation(
            "provide at least one of: title, description, status, priority".into(),
        ));
    }
    let task = task_db::find(&state.db, id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Task {id} not found")))?;

    if !actor.is_admin() {
        if task.assigned_to_id != Some(actor.id) {
            return Err(AppError::Forbidden(
                "You can only update tasks assigned to you".into(),
            ));
        }
        if !req.only_status() {
            return Err(AppError::Forbidden(
                "Staff can only change the status of their tasks".into(),
            ));
        }
    }

    let changes = TaskChanges {
        title: req.title.as_deref().map(validate::title).transpose()?,
        description: req
            .description
            .as_deref()
            .map(validate::description)
            .transpose()?,
        status: req.status,
        priority: req.priority,
    };
    if !task_db::update(&state.db, id, &changes).await? {
        return Err(AppError::NotFound(format!("Task {id} not found")));
    }
    state.cache.invalidate_my_tasks(task.assigned_to_id).await;
    load(state, id).await
}

/// Tasks assigned to the caller, served from the per-user cache when possible.
pub async fn my_tasks(state: &AppState, actor: &AuthUser) -> AppResult<MyTasksResponse> {
    let key = cache::my_tasks_key(actor.id);
    if let Some(snapshot) = state.cache.get_json::<MyTasksSnapshot>(&key).await {
        return Ok(MyTasksResponse::new(snapshot, true));
    }

    let user = users::find_by_id(&state.db, actor.id)
        .await?
        .ok_or(AppError::Unauthorized)?;
    let tasks = task_db::list_assigned_to(&state.db, actor.id).await?;
    let snapshot = MyTasksSnapshot {
        user: MyTasksUser {
            email: user.email,
            role: user.role,
        },
        summary: MyTasksSummary {
            total_assigned_tasks: tasks.len(),
        },
        tasks,
    };
    state
        .cache
        .set_json(&key, &snapshot, state.config.cache_ttl)
        .await;
    Ok(MyTasksResponse::new(snapshot, false))
}

async fn load(state: &AppState, id: Uuid) -> AppResult<TaskDto> {
    task_db::find_dto(&state.db, id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Task {id} not found")))
}
