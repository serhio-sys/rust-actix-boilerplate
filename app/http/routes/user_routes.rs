use actix_web::{middleware::from_fn, web};

use crate::http::{
    controller::user_controller::{self, UserController},
    middleware::auth_middleware::auth_middleware,
};

pub fn init(cfg: &mut web::ServiceConfig, controller: web::Data<UserController>) {
    cfg.service(
        web::scope("/users")
            .app_data(controller)
            .wrap(from_fn(auth_middleware))
            .route("", web::get().to(user_controller::find_all))
            .service(
                web::resource("/me")
                    .route(web::get().to(user_controller::find_me))
                    .route(web::patch().to(user_controller::update))
                    .route(web::delete().to(user_controller::delete)),
            ),
    );
}
