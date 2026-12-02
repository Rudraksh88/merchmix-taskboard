use axum::{
    http::{header, HeaderName, HeaderValue, Method},
    middleware, Router,
};
use tower_http::cors::{AllowOrigin, CorsLayer};
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

use crate::{
    error::AppError,
    logging::{self, CACHE_HEADER, REQUEST_ID_HEADER},
    openapi::ApiDoc,
    routes,
    state::AppState,
};

/// The complete HTTP application: routes, Swagger UI, CORS and request logging.
pub fn build(state: AppState) -> Router {
    Router::new()
        .merge(routes::router(state.config.dev_routes))
        .merge(SwaggerUi::new("/docs").url("/openapi.json", ApiDoc::openapi()))
        .fallback(|| async { AppError::NotFound("Route not found".into()) })
        .layer(cors(&state.config.cors_origins))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            logging::request_logger,
        ))
        .with_state(state)
}

fn cors(origins: &[String]) -> CorsLayer {
    let origins: Vec<HeaderValue> = origins
        .iter()
        .filter_map(|origin| origin.parse().ok())
        .collect();
    CorsLayer::new()
        .allow_origin(AllowOrigin::list(origins))
        .allow_methods([Method::GET, Method::POST, Method::PATCH, Method::OPTIONS])
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE])
        .expose_headers([
            HeaderName::from_static(CACHE_HEADER),
            HeaderName::from_static(REQUEST_ID_HEADER),
        ])
}
