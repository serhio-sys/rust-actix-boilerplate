use actix_web::{middleware::from_fn, web};

use crate::http::{
    controller::user_controller::{self, UserController},
    middleware::auth_middleware::{admin_middleware, auth_middleware},
};

pub fn init(cfg: &mut web::ServiceConfig, controller: web::Data<UserController>) {
    cfg.service(
        web::scope("/admin").wrap(from_fn(auth_middleware)).service(
            web::scope("")
                .wrap(from_fn(admin_middleware))
                .app_data(controller)
                .service(
                    web::resource("/users")
                        .route(web::get().to(user_controller::admin_find_all))
                        .route(web::post().to(user_controller::admin_create)),
                )
                .service(
                    web::resource("/users/{id}")
                        .route(web::get().to(user_controller::admin_find_by_id))
                        .route(web::patch().to(user_controller::admin_update))
                        .route(web::delete().to(user_controller::admin_delete)),
                ),
        ),
    );
}
