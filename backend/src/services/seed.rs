//! Validation fixtures: the Admin and James Bond accounts.

use crate::{
    auth::password,
    db::{self, users},
    dto::SeededUser,
    error::AppResult,
    models::Role,
    state::AppState,
};

pub struct SeedUser {
    pub full_name: &'static str,
    pub email: &'static str,
    pub password: &'static str,
    pub role: Role,
}

pub const ADMIN: SeedUser = SeedUser {
    full_name: "Admin",
    email: "admin@example.com",
    password: "AdminPass123!",
    role: Role::Admin,
};

pub const JAMES_BOND: SeedUser = SeedUser {
    full_name: "James Bond",
    email: "jamesbond@example.com",
    password: "BondPass007!",
    role: Role::Staff,
};

/// Idempotent: existing users are returned unchanged with `created: false`.
pub async fn seed_users(state: &AppState) -> AppResult<Vec<SeededUser>> {
    let mut seeded = Vec::new();
    for seed in [&ADMIN, &JAMES_BOND] {
        if let Some(existing) = users::find_by_email(&state.db, seed.email).await? {
            seeded.push(SeededUser {
                user: existing.into(),
                created: false,
            });
            continue;
        }
        let hash = password::hash_password(seed.password.to_owned()).await?;
        let entry =
            match users::insert_if_absent(&state.db, seed.full_name, seed.email, &hash, seed.role)
                .await?
            {
                Some(user) => SeededUser {
                    user: user.into(),
                    created: true,
                },
                // A concurrent seed call inserted it between our lookup and insert.
                None => {
                    let user = users::find_by_email(&state.db, seed.email)
                        .await?
                        .ok_or_else(|| anyhow::anyhow!("seed user {} vanished", seed.email))?;
                    SeededUser {
                        user: user.into(),
                        created: false,
                    }
                }
            };
        seeded.push(entry);
    }
    Ok(seeded)
}

/// Clears tasks, challenges and emails (users stay) and drops cached task lists.
pub async fn reset(state: &AppState) -> AppResult<()> {
    db::reset_dev_data(&state.db).await?;
    state.cache.clear_my_tasks().await;
    Ok(())
}
