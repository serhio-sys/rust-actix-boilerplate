use actix_web::{middleware::from_fn, web};

use crate::http::{
    controller::mail_controller::{self, MailController},
    middleware::auth_middleware::auth_middleware,
};

pub fn init(cfg: &mut web::ServiceConfig, controller: web::Data<MailController>) {
    cfg.service(
        web::scope("/mail")
            .app_data(controller)
            .wrap(from_fn(auth_middleware))
            .route("/send", web::post().to(mail_controller::send)),
    );
}
