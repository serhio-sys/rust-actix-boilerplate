use std::io;

use app::{container, http::server};
use config::CONFIGURATION;

#[actix_web::main]
async fn main() -> io::Result<()> {
    env_logger::init_from_env(env_logger::Env::default().default_filter_or("info"));

    let container = container::new()
        .await
        .map_err(|error| io::Error::other(error.to_string()))?;

    log::info!("Starting server on http://0.0.0.0:{}", CONFIGURATION.port);
    server::start_server(container).await
}
