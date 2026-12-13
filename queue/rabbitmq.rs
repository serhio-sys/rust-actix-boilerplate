use std::borrow::Cow;

use lapin::{
    options::{BasicConsumeOptions, BasicPublishOptions, QueueDeclareOptions},
    types::FieldTable,
    BasicProperties, Channel, Connection, ConnectionProperties, Consumer,
};
use models::queue::EmailJob;
use thiserror::Error;

pub const EMAIL_QUEUE: &str = "email_queue";

#[derive(Debug, Error)]
pub enum QueueError {
    #[error(transparent)]
    Lapin(#[from] lapin::Error),
    #[error(transparent)]
    Serialize(#[from] serde_json::Error),
}

pub struct RabbitMq {
    _connection: Connection,
    channel: Channel,
}

impl RabbitMq {
    pub async fn connect(url: &str) -> Result<Self, QueueError> {
        let connection =
            Connection::connect(&with_default_vhost(url), ConnectionProperties::default()).await?;
        let channel = connection.create_channel().await?;

        channel
            .queue_declare(
                EMAIL_QUEUE.into(),
                QueueDeclareOptions {
                    durable: true,
                    ..Default::default()
                },
                FieldTable::default(),
            )
            .await?;

        Ok(RabbitMq {
            _connection: connection,
            channel,
        })
    }

    pub async fn publish_email(&self, job: &EmailJob) -> Result<(), QueueError> {
        let payload = serde_json::to_vec(job)?;

        self.channel
            .basic_publish(
                "".into(),
                EMAIL_QUEUE.into(),
                BasicPublishOptions::default(),
                &payload,
                BasicProperties::default().with_content_type("application/json".into()),
            )
            .await?;

        Ok(())
    }

    pub async fn consume_email(&self) -> Result<Consumer, QueueError> {
        Ok(self
            .channel
            .basic_consume(
                EMAIL_QUEUE.into(),
                "email_worker".into(),
                BasicConsumeOptions::default(),
                FieldTable::default(),
            )
            .await?)
    }
}

/// Lapin parses an empty URI path as an empty vhost. The conventional
/// `amqp://user:pass@host:5672/` means the default `/` vhost, so fill it in.
fn with_default_vhost(url: &str) -> Cow<'_, str> {
    let (without_query, query) = match url.split_once('?') {
        Some((head, query)) => (head, Some(query)),
        None => (url, None),
    };

    let Some((scheme, rest)) = without_query.split_once("://") else {
        return Cow::Borrowed(url);
    };

    let (authority, path) = match rest.find('/') {
        Some(index) => (&rest[..index], &rest[index + 1..]),
        None => (rest, ""),
    };

    if !path.is_empty() {
        return Cow::Borrowed(url);
    }

    let mut normalized = format!("{scheme}://{authority}/%2f");
    if let Some(query) = query {
        normalized.push('?');
        normalized.push_str(query);
    }

    Cow::Owned(normalized)
}

#[cfg(test)]
mod tests {
    use super::with_default_vhost;

    #[test]
    fn fills_in_the_default_vhost() {
        assert_eq!(
            with_default_vhost("amqp://user:pass@localhost:5672/"),
            "amqp://user:pass@localhost:5672/%2f"
        );
        assert_eq!(
            with_default_vhost("amqp://user:pass@localhost:5672"),
            "amqp://user:pass@localhost:5672/%2f"
        );
        assert_eq!(
            with_default_vhost("amqp://user:pass@localhost:5672/?heartbeat=30"),
            "amqp://user:pass@localhost:5672/%2f?heartbeat=30"
        );
        assert_eq!(
            with_default_vhost("amqp://user:pass@localhost:5672/%2f"),
            "amqp://user:pass@localhost:5672/%2f"
        );
        assert_eq!(
            with_default_vhost("amqp://user:pass@localhost:5672/custom"),
            "amqp://user:pass@localhost:5672/custom"
        );
    }
}
