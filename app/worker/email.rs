use futures_util::StreamExt;
use lapin::{
    message::Delivery,
    options::{BasicAckOptions, BasicNackOptions},
    Consumer,
};
use models::queue::{EmailJob, WelcomeBody};
use services::mail::{MailError, MailService};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum EmailWorkerError {
    #[error("malformed email message: {0}")]
    Malformed(String),
    #[error(transparent)]
    Mail(#[from] MailError),
}

impl EmailWorkerError {
    fn requeue(&self) -> bool {
        !matches!(self, EmailWorkerError::Malformed(_))
    }
}

pub async fn run(mut consumer: Consumer, mail: MailService) {
    while let Some(delivery) = consumer.next().await {
        let delivery = match delivery {
            Ok(delivery) => delivery,
            Err(error) => {
                log::error!("failed to receive email delivery: {error}");
                break;
            }
        };

        if let Err(error) = process(&delivery, &mail).await {
            let requeue = error.requeue();
            log::error!("failed to process email (requeued: {requeue}): {error}");

            if let Err(error) = delivery
                .acker
                .nack(BasicNackOptions {
                    requeue,
                    ..Default::default()
                })
                .await
            {
                log::error!("failed to nack email: {error}");
            }
            continue;
        }

        if let Err(error) = delivery.acker.ack(BasicAckOptions::default()).await {
            log::error!("failed to ack email: {error}");
        }
    }
}

async fn process(delivery: &Delivery, mail: &MailService) -> Result<(), EmailWorkerError> {
    let job: EmailJob = serde_json::from_slice(&delivery.data)
        .map_err(|error| EmailWorkerError::Malformed(format!("invalid job payload: {error}")))?;
    let body: WelcomeBody = serde_json::from_value(job.object)
        .map_err(|error| EmailWorkerError::Malformed(format!("invalid job object: {error}")))?;

    mail.send_template(&job.to, &job.subject, &job.template, &body)
        .await?;

    log::info!("email sent to {}", job.to);
    Ok(())
}
