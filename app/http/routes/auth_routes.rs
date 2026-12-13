use actix_web::{middleware::from_fn, web};

use crate::http::{controller::auth_controller, middleware::auth_middleware::auth_middleware};

pub fn init(cfg: &mut web::ServiceConfig, controller: web::Data<auth_controller::AuthController>) {
    cfg.service(
        web::scope("/auth")
            .app_data(controller)
            .route("/register", web::post().to(auth_controller::register))
            .route("/login", web::post().to(auth_controller::login))
            .route("/oauth", web::get().to(auth_controller::oauth_url))
            .route(
                "/google/login",
                web::post().to(auth_controller::google_login),
            )
            .service(
                web::resource("/logout")
                    .wrap(from_fn(auth_middleware))
                    .route(web::post().to(auth_controller::logout)),
            ),
    );
}
