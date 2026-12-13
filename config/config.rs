use std::env;

use once_cell::sync::Lazy;

pub static CONFIGURATION: Lazy<Configuration> = Lazy::new(Configuration::load);
pub static WORKER_CONFIGURATION: Lazy<WorkerConfiguration> = Lazy::new(WorkerConfiguration::load);

pub struct Configuration {
    pub database_host: String,
    pub database_port: u16,
    pub database_name: String,
    pub database_user: String,
    pub database_password: String,
    pub jwt_secret: String,
    pub jwt_ttl: u64,
    pub admin_email: String,
    pub admin_password: String,
    pub create_drop_mode: bool,
    pub port: u16,
    pub allowed_cors_origins: Vec<String>,
    pub rabbitmq_url: Option<String>,
    pub oauth: OAuthConfig,
}

#[derive(Clone, Debug, Default)]
pub struct OAuthConfig {
    pub google_client_id: String,
    pub google_client_secret: String,
    pub google_callback_url: String,
}

impl OAuthConfig {
    pub fn is_configured(&self) -> bool {
        !self.google_client_id.is_empty()
            && !self.google_client_secret.is_empty()
            && !self.google_callback_url.is_empty()
    }
}

pub struct WorkerConfiguration {
    pub rabbitmq_url: String,
    pub mail: MailConfig,
}

#[derive(Clone, Debug)]
pub struct MailConfig {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub from_email: String,
    pub from_name: String,
    pub templates_dir: String,
}

impl Configuration {
    fn load() -> Self {
        // A missing .env is fine: variables may come from the environment.
        let _ = dotenvy::dotenv();

        let configuration = Configuration {
            database_host: required("DATABASE_HOST"),
            database_port: optional("DATABASE_PORT", "5432")
                .parse()
                .expect("DATABASE_PORT must be a number"),
            database_name: required("DATABASE_NAME"),
            database_user: required("DATABASE_USER"),
            database_password: required("DATABASE_PASSWORD"),
            jwt_secret: required("JWT_SECRET"),
            jwt_ttl: optional("JWT_TTL", "259200")
                .parse()
                .expect("JWT_TTL must be a number"),
            admin_email: optional("ADMIN_EMAIL", "admin@example.com"),
            admin_password: optional("ADMIN_PASSWORD", "admin-password"),
            create_drop_mode: optional("CREATE_DROP_MODE", "false")
                .parse()
                .expect("CREATE_DROP_MODE must be true or false"),
            port: optional("PORT", "8080")
                .parse()
                .expect("PORT must be a number"),
            allowed_cors_origins: optional("ALLOWED_CORS_ORIGINS", "http://localhost:3000")
                .split(',')
                .map(|origin| origin.trim().to_owned())
                .collect(),
            rabbitmq_url: env::var("RABBITMQ_URL")
                .ok()
                .filter(|url| !url.trim().is_empty()),
            oauth: OAuthConfig {
                google_client_id: optional("APP_GOOGLE_CLIENT_ID", ""),
                google_client_secret: optional("APP_GOOGLE_CLIENT_SECRET", ""),
                google_callback_url: optional("APP_GOOGLE_CALLBACK_URL", ""),
            },
        };

        if configuration.admin_email == "admin@example.com"
            || configuration.admin_password == "admin-password"
        {
            log::warn!(
                "ADMIN_EMAIL or ADMIN_PASSWORD uses a default value; change both before deploying"
            );
        }

        configuration
    }

    pub fn database_url(&self) -> String {
        let mut url = url::Url::parse("postgres://localhost").expect("valid base database URL");

        url.set_username(&self.database_user)
            .expect("cannot set database user");
        url.set_password(Some(&self.database_password))
            .expect("cannot set database password");
        url.set_host(Some(&self.database_host))
            .expect("invalid DATABASE_HOST");
        url.set_port(Some(self.database_port))
            .expect("invalid DATABASE_PORT");
        url.set_path(&self.database_name);
        url.query_pairs_mut().append_pair("sslmode", "disable");

        url.to_string()
    }
}

impl WorkerConfiguration {
    fn load() -> Self {
        let _ = dotenvy::dotenv();

        WorkerConfiguration {
            rabbitmq_url: required("RABBITMQ_URL"),
            mail: MailConfig {
                host: required("MAIL_HOST"),
                port: optional("MAIL_PORT", "587")
                    .parse()
                    .expect("MAIL_PORT must be a number"),
                username: required("MAIL_USERNAME"),
                password: required("MAIL_PASSWORD"),
                from_email: required("MAIL_FROM_EMAIL"),
                from_name: optional("MAIL_FROM_NAME", "My App"),
                templates_dir: optional("MAIL_TEMPLATES_DIR", "templates"),
            },
        }
    }
}

fn required(key: &str) -> String {
    env::var(key).unwrap_or_else(|_| panic!("Environment variable {key} is required"))
}

fn optional(key: &str, fallback: &str) -> String {
    env::var(key).unwrap_or_else(|_| fallback.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn configuration() -> Configuration {
        Configuration {
            database_host: "localhost".to_owned(),
            database_port: 5432,
            database_name: "my db".to_owned(),
            database_user: "user@example.com".to_owned(),
            database_password: "p@ss:word/with?reserved#chars".to_owned(),
            jwt_secret: "secret".to_owned(),
            jwt_ttl: 60,
            admin_email: "admin@example.com".to_owned(),
            admin_password: "admin-password".to_owned(),
            create_drop_mode: false,
            port: 8080,
            allowed_cors_origins: vec![],
            rabbitmq_url: None,
            oauth: OAuthConfig::default(),
        }
    }

    #[test]
    fn database_url_encodes_reserved_credentials_and_database_name() {
        let raw = configuration().database_url();

        assert!(raw.contains("user%40example.com"));
        assert!(raw.contains("p%40ss%3Aword%2Fwith%3Freserved%23chars"));
        assert!(raw.contains("@localhost:5432/my%20db"));
        assert!(raw.contains("sslmode=disable"));

        let url = url::Url::parse(&raw).unwrap();
        assert_eq!(url.host_str(), Some("localhost"));
        assert_eq!(url.port(), Some(5432));
    }
}
