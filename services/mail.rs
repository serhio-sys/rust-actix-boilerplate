use std::fs;

use config::MailConfig;
use handlebars::Handlebars;
use lettre::{
    message::{header::ContentType, Mailbox, Message},
    transport::smtp::{authentication::Credentials, AsyncSmtpTransport},
    AsyncTransport, Tokio1Executor,
};
use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum MailError {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Template(#[from] handlebars::TemplateError),
    #[error(transparent)]
    Render(#[from] handlebars::RenderError),
    #[error("no .html templates found in {0}")]
    NoTemplates(String),
    #[error(transparent)]
    Address(#[from] lettre::address::AddressError),
    #[error(transparent)]
    Email(#[from] lettre::error::Error),
    #[error(transparent)]
    Transport(#[from] lettre::transport::smtp::Error),
}

pub struct MailService {
    config: MailConfig,
    templates: Handlebars<'static>,
    transport: AsyncSmtpTransport<Tokio1Executor>,
}

impl MailService {
    pub fn new(config: MailConfig) -> Result<Self, MailError> {
        let templates = load_templates(&config.templates_dir)?;

        // shortcut: implicit TLS on 465, STARTTLS elsewhere; plain SMTP servers
        // need builder_dangerous + an explicit MAIL_USE_TLS switch.
        let mut builder = if config.port == 465 {
            AsyncSmtpTransport::<Tokio1Executor>::relay(&config.host)?
        } else {
            AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&config.host)?
        }
        .port(config.port);

        if !config.username.trim().is_empty() {
            builder = builder.credentials(Credentials::new(
                config.username.clone(),
                config.password.clone(),
            ));
        }

        Ok(MailService {
            config,
            templates,
            transport: builder.build(),
        })
    }

    pub fn render(&self, template: &str, data: &impl Serialize) -> Result<String, MailError> {
        Ok(self.templates.render(template, data)?)
    }

    pub async fn send_template(
        &self,
        to: &str,
        subject: &str,
        template: &str,
        data: &impl Serialize,
    ) -> Result<(), MailError> {
        let html = self.render(template, data)?;

        let email = Message::builder()
            .from(Mailbox::new(
                Some(self.config.from_name.clone()),
                self.config.from_email.parse()?,
            ))
            .to(to.parse()?)
            .subject(subject)
            .header(ContentType::TEXT_HTML)
            .body(html)?;

        self.transport.send(email).await?;
        Ok(())
    }
}

// shortcut: only top-level templates are loaded; use a recursive walk if the
// templates directory grows subfolders.
fn load_templates(directory: &str) -> Result<Handlebars<'static>, MailError> {
    let mut handlebars = Handlebars::new();
    let mut found = false;

    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("html") {
            continue;
        }

        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };

        handlebars.register_template_string(name, fs::read_to_string(&path)?)?;
        found = true;
    }

    if !found {
        return Err(MailError::NoTemplates(directory.to_owned()));
    }

    Ok(handlebars)
}

#[cfg(test)]
mod tests {
    use super::*;
    use models::queue::WelcomeBody;

    #[test]
    fn renders_a_template() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory =
            std::env::temp_dir().join(format!("mail-templates-{}-{unique}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();
        fs::write(directory.join("welcome.html"), "<h1>Welcome {{name}}</h1>").unwrap();

        let service = MailService::new(MailConfig {
            host: "localhost".to_owned(),
            port: 587,
            username: String::new(),
            password: String::new(),
            from_email: "test@example.com".to_owned(),
            from_name: "Test".to_owned(),
            templates_dir: directory.to_string_lossy().into_owned(),
        })
        .unwrap();

        let html = service
            .render(
                "welcome.html",
                &WelcomeBody {
                    name: "John".to_owned(),
                },
            )
            .unwrap();

        assert_eq!(html, "<h1>Welcome John</h1>");
        fs::remove_dir_all(&directory).ok();
    }
}
