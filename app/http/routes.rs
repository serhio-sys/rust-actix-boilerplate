use actix_web::{http::StatusCode, middleware::from_fn, web, HttpResponse};
use shared::responses::ErrorResponse;
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

use crate::{
    container::Container,
    http::{
        controller::{swagger::ApiDoc, websocket_controller},
        middleware::auth_middleware::ws_auth_middleware,
    },
};

pub mod admin_routes;
pub mod auth_routes;
pub mod mail_routes;
pub mod user_routes;

pub fn init_routes(cfg: &mut web::ServiceConfig, container: &Container) {
    let auth_controller = web::Data::new(container.controllers.auth_controller.clone());
    let user_controller = web::Data::new(container.controllers.user_controller.clone());
    let admin_user_controller = user_controller.clone();
    let mail_controller = web::Data::new(container.controllers.mail_controller.clone());
    let ws_controller = web::Data::new(container.controllers.websocket_controller.clone());

    cfg.service(web::scope("/api").configure(move |scope| {
        auth_routes::init(scope, auth_controller);
        user_routes::init(scope, user_controller);
        admin_routes::init(scope, admin_user_controller);
        mail_routes::init(scope, mail_controller);
    }));

    cfg.service(
        web::resource("/ws")
            .app_data(ws_controller)
            .wrap(from_fn(ws_auth_middleware))
            .route(web::get().to(websocket_controller::connect)),
    );

    cfg.service(
        web::resource("/health")
            .route(web::get().to(health))
            .route(web::head().to(health)),
    );

    cfg.service(
        SwaggerUi::new("/swagger-ui/{_:.*}").url("/api-docs/openapi.json", ApiDoc::openapi()),
    );

    cfg.default_service(web::route().to(not_found));
}

async fn health() -> HttpResponse {
    HttpResponse::Ok().finish()
}

async fn not_found() -> HttpResponse {
    HttpResponse::build(StatusCode::NOT_FOUND).json(ErrorResponse::new_error("Not found"))
}
