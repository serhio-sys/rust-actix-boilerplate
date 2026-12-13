use std::error::Error;

use app::worker::email;
use config::WORKER_CONFIGURATION;
use queue::RabbitMq;
use services::mail::MailService;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    env_logger::init_from_env(env_logger::Env::default().default_filter_or("info"));

    let config = &*WORKER_CONFIGURATION;
    let mail = MailService::new(config.mail.clone())?;
    let rabbitmq = RabbitMq::connect(&config.rabbitmq_url).await?;
    let consumer = rabbitmq.consume_email().await?;

    log::info!("worker started");

    tokio::select! {
        _ = tokio::signal::ctrl_c() => log::info!("shutting down"),
        _ = email::run(consumer, mail) => log::error!("email consumer stopped"),
    }

    Ok(())
}
