use utoipa::{
    openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme},
    Modify, OpenApi,
};

use crate::{error::ErrorBody, routes};

#[derive(OpenApi)]
#[openapi(
    info(
        title = "TaskBoard API",
        description = "Email 2FA login, JWT auth, role-based task management and a per-user cached task view.\n\nFlow: `POST /seed/users` -> `POST /auth/login` -> `GET /dev/email-logs/latest` -> `POST /auth/verify-2fa` -> use the token with **Authorize**."
    ),
    paths(
        routes::health::health,
        routes::auth::login,
        routes::auth::verify_2fa,
        routes::auth::me,
        routes::users::list,
        routes::tasks::list,
        routes::tasks::create,
        routes::tasks::assign,
        routes::tasks::unassign,
        routes::tasks::update,
        routes::tasks::view_my_tasks,
        routes::dev::seed_users,
        routes::dev::reset,
        routes::dev::latest_email,
    ),
    components(schemas(ErrorBody)),
    modifiers(&BearerAuth),
    tags(
        (name = "auth", description = "Password + emailed code login"),
        (name = "tasks", description = "Task management"),
        (name = "users", description = "User directory"),
        (name = "dev", description = "Development-only helpers (DEV_ROUTES=true)"),
        (name = "system", description = "Health"),
    )
)]
pub struct ApiDoc;

struct BearerAuth;

impl Modify for BearerAuth {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let components = openapi.components.get_or_insert_with(Default::default);
        components.add_security_scheme(
            "bearer",
            SecurityScheme::Http(
                HttpBuilder::new()
                    .scheme(HttpAuthScheme::Bearer)
                    .bearer_format("JWT")
                    .build(),
            ),
        );
    }
}
