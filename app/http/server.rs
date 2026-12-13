use actix_cors::Cors;
use actix_web::{
    middleware::Logger,
    web::{self, JsonConfig},
    App, HttpServer,
};
use config::CONFIGURATION;

use crate::{container::Container, http::routes};

pub async fn start_server(container: Container) -> std::io::Result<()> {
    let container = web::Data::new(container);

    HttpServer::new(move || {
        let mut cors = Cors::default()
            .allowed_methods(vec!["GET", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"])
            .allowed_headers(vec![
                "Accept",
                "Authorization",
                "Content-Type",
                "X-CSRF-Token",
            ])
            .expose_headers(vec!["Content-Length"])
            .max_age(300);

        for origin in &CONFIGURATION.allowed_cors_origins {
            cors = cors.allowed_origin(origin);
        }

        let routes_container = container.clone();

        App::new()
            .app_data(container.clone())
            .app_data(JsonConfig::default().limit(4 * 1024 * 1024))
            .wrap(Logger::default())
            .wrap(cors)
            .configure(move |cfg| {
                routes::init_routes(cfg, routes_container.get_ref());
            })
    })
    .bind(("0.0.0.0", CONFIGURATION.port))?
    .run()
    .await
}
