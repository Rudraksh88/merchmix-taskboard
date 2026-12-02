# TaskBoard API contract

Base URL (dev): `http://localhost:8080`. All bodies are JSON. Timestamps are RFC 3339 UTC strings. IDs are UUID v4 strings.
Swagger UI: `/docs`, OpenAPI JSON: `/openapi.json`.

## Auth

Protected routes need `Authorization: Bearer <access_token>`. The token is issued only by `POST /auth/verify-2fa`.

## Errors

Every non-2xx response has this shape:

```json
{ "error": { "code": "forbidden", "message": "Only admins can create tasks" } }
```

| HTTP | `error.code` values |
| --- | --- |
| 400 | `bad_request` |
| 401 | `unauthorized` (missing/invalid/expired JWT), `invalid_credentials`, `invalid_code`, `challenge_expired`, `challenge_used`, `too_many_attempts` |
| 403 | `forbidden` |
| 404 | `not_found` |
| 409 | `conflict` |
| 422 | `validation_error` (message names the field) |
| 500 | `internal_error` |

## Shared objects

```jsonc
// User
{ "id": "uuid", "full_name": "James Bond", "email": "jamesbond@example.com", "role": "admin" | "staff", "created_at": "...", "updated_at": "..." }

// Task
{
  "id": "uuid",
  "title": "string",
  "description": "string | null",
  "status": "todo" | "in_progress" | "done",
  "priority": "low" | "medium" | "high",
  "created_by": "admin@example.com",
  "assigned_to": "jamesbond@example.com" | null,
  "created_at": "...",
  "updated_at": "..."
}
```

## Endpoints

### `GET /health` (public)
`200 {"status":"ok"}`

### `POST /seed/users` (public, dev only)
Idempotent. Creates the two validation users if missing.
`200 {"users":[{...User, "created": true}, ...]}`

Seeded credentials:

| User | Email | Password | Role |
| --- | --- | --- | --- |
| Admin | `admin@example.com` | `AdminPass123!` | admin |
| James Bond | `jamesbond@example.com` | `BondPass007!` | staff |

### `POST /dev/reset` (public, dev only)
Deletes all tasks, challenges and email logs, flushes the cache. Keeps users.
`200 {"status":"reset"}`

### `POST /auth/login` (public)
Body `{"email":"...","password":"..."}`.
`200 {"login_challenge_id":"uuid","expires_at":"...","message":"Verification code sent to j***@example.com"}`
No JWT here. Wrong email or password: `401 invalid_credentials`.

### `GET /dev/email-logs/latest?email=<optional>` (public, dev only)
Latest dev email, optionally for one recipient.
`200 {"id":"uuid","to":"...","subject":"...","body":"...","code":"482913","created_at":"..."}`
None yet: `404 not_found`.

### `POST /auth/verify-2fa` (public)
Body `{"login_challenge_id":"uuid","code":"482913"}`.
`200 {"access_token":"<jwt>","token_type":"Bearer","expires_in":3600,"user":User}`
Errors: `401 invalid_code | challenge_expired | challenge_used | too_many_attempts`, `404 not_found` (unknown challenge).
Codes are 6 digits, expire after 5 minutes, single use, max 5 wrong attempts.

### `GET /auth/me` (any role)
`200 User`

### `GET /users?role=staff` (admin)
`200 {"users":[User,...]}`. `role` filter is optional.

### `GET /tasks` (admin)
All tasks, newest first. `200 {"tasks":[Task,...]}`

### `POST /tasks` (admin)
Body `{"title":"...","description":"optional","priority":"low|medium|high","status":"optional, default todo"}`.
`201 Task`. Staff caller: `403 forbidden` ("Only admins can create tasks").
Title: 1..=200 chars after trim, else `422`.

### `POST /tasks/assign` (admin)
Body `{"task_ids":["uuid",...],"assignee_email":"jamesbond@example.com"}`.
All-or-nothing. `200 {"assignee":User,"tasks":[Task,...]}`.
Unknown task id or user: `404`. Empty `task_ids`: `422`. Staff caller: `403`.
Invalidates the task cache of the new assignee and of any previous assignee.

### `POST /tasks/unassign` (admin)
Added after the original spec (see README, "Requirements beyond the spec").
Body `{"task_ids":["uuid",...]}`.
Clears the assignee of every listed task, all or nothing. `200 {"tasks":[Task,...]}` (each with `assigned_to: null`).
Already-unassigned tasks are accepted and left unchanged. Unknown task id: `404`. Empty `task_ids`: `422`. Staff caller: `403` ("Only admins can unassign tasks").
Invalidates the task cache of every user who lost a task.

### `PATCH /tasks/{id}` (admin: any field; staff: only `status` of a task assigned to them)
Body: any of `{"title","description","status","priority"}`.
`200 Task`. Invalidates the assignee's task cache.

### `GET /tasks/view-my-tasks` (any role)
Tasks assigned to the caller, ordered high > medium > low priority, then oldest first. Cached per user.

```json
{
  "user": { "email": "jamesbond@example.com", "role": "staff" },
  "tasks": [ Task, ... ],
  "summary": { "total_assigned_tasks": 3 },
  "cache": { "hit": false }
}
```
First call after a change: `cache.hit=false`; repeat call: `cache.hit=true`. Also sets header `x-cache: HIT|MISS`.
