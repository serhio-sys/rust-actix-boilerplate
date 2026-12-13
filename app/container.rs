use std::{error::Error, sync::Arc};

use bcrypt::{hash, DEFAULT_COST};
use config::CONFIGURATION;
use diesel::RunQueryDsl;
use diesel_migrations::{embed_migrations, EmbeddedMigrations, MigrationHarness};
use models::user::{NewUser, ADMIN_ROLE, USER_ROLE};
use queue::RabbitMq;
use repositories::{
    new_pool, session_repository::SessionRepository, user_repository::UserRepository,
};
use services::{auth_service::AuthService, google_oauth::GoogleOAuth, user_service::UserService};
use uuid::Uuid;
use validator::ValidateEmail;
use websocket::manager::Manager;

use crate::http::controller::{
    auth_controller::AuthController, mail_controller::MailController,
    user_controller::UserController, websocket_controller::WebSocketController,
};

const MIGRATIONS: EmbeddedMigrations = embed_migrations!("migrations");

#[derive(Clone)]
pub struct Container {
    pub services: Services,
    pub controllers: Controllers,
}

#[derive(Clone)]
pub struct Services {
    pub user_service: Arc<UserService>,
    pub auth_service: Arc<AuthService>,
}

#[derive(Clone)]
pub struct Controllers {
    pub user_controller: UserController,
    pub auth_controller: AuthController,
    pub mail_controller: MailController,
    pub websocket_controller: WebSocketController,
}

pub async fn new() -> Result<Container, Box<dyn Error + Send + Sync>> {
    let pool = new_pool(&CONFIGURATION.database_url())?;
    let mut connection = pool.get()?;

    if CONFIGURATION.create_drop_mode {
        log::warn!("CREATE_DROP_MODE is enabled: dropping users, sessions and migration history");
        diesel::sql_query("DROP TABLE IF EXISTS sessions CASCADE").execute(&mut connection)?;
        diesel::sql_query("DROP TABLE IF EXISTS users CASCADE").execute(&mut connection)?;
        diesel::sql_query("DROP TABLE IF EXISTS __diesel_schema_migrations")
            .execute(&mut connection)?;
    }

    connection.run_pending_migrations(MIGRATIONS)?;
    drop(connection);

    let rabbitmq = match &CONFIGURATION.rabbitmq_url {
        Some(url) => match RabbitMq::connect(url).await {
            Ok(rabbitmq) => Some(Arc::new(rabbitmq)),
            Err(error) => {
                log::warn!("failed to connect to RabbitMQ, mail queue disabled: {error}");
                None
            }
        },
        None => {
            log::warn!("RABBITMQ_URL is not set, mail queue disabled");
            None
        }
    };

    let user_repository = Arc::new(UserRepository::new(pool.clone()));

    if CONFIGURATION.create_drop_mode {
        if let Err(error) = seed_dummy_user(&user_repository) {
            log::error!("failed to seed the dummy user: {error}");
        }
    }

    if let Err(error) = ensure_admin(&user_repository) {
        log::error!("failed to ensure the default admin user: {error}");
    }

    let oauth = if CONFIGURATION.oauth.is_configured() {
        Some(Arc::new(GoogleOAuth::new(CONFIGURATION.oauth.clone())?))
    } else {
        log::warn!("Google OAuth is not configured; /api/auth/oauth will return 503");
        None
    };

    let session_repository = Arc::new(SessionRepository::new(pool));

    let user_service = Arc::new(UserService::new(
        Arc::clone(&user_repository),
        Arc::clone(&session_repository),
    ));
    let auth_service = Arc::new(AuthService::new(user_repository, session_repository, oauth));

    let controllers = Controllers {
        user_controller: UserController::new(Arc::clone(&user_service)),
        auth_controller: AuthController::new(Arc::clone(&auth_service)),
        mail_controller: MailController::new(rabbitmq),
        websocket_controller: WebSocketController::new(Manager::default()),
    };

    Ok(Container {
        services: Services {
            user_service,
            auth_service,
        },
        controllers,
    })
}

fn seed_dummy_user(user_repository: &UserRepository) -> Result<(), Box<dyn Error + Send + Sync>> {
    let email = "john@example.com";

    match user_repository.find_by_email(email) {
        Ok(_) => return Ok(()),
        Err(error) if error.is_not_found() => {}
        Err(error) => return Err(error.into()),
    }

    user_repository.create(NewUser {
        id: Uuid::now_v7(),
        first_name: "John".to_owned(),
        last_name: "Doe".to_owned(),
        email: email.to_owned(),
        phone: None,
        password: hash("john", DEFAULT_COST)?,
        role: USER_ROLE.to_owned(),
        auth_provider: None,
    })?;
    log::info!("dummy user created: {email} / john");

    Ok(())
}

fn ensure_admin(user_repository: &UserRepository) -> Result<(), Box<dyn Error + Send + Sync>> {
    if user_repository.count_admins()? > 0 {
        log::debug!("an admin user already exists; skipping default admin creation");
        return Ok(());
    }

    let email = CONFIGURATION.admin_email.trim().to_lowercase();
    if !email.validate_email() {
        log::error!("invalid ADMIN_EMAIL: {email}");
        return Ok(());
    }
    if CONFIGURATION.admin_password.len() < 4 {
        log::error!("ADMIN_PASSWORD must be at least 4 characters long");
        return Ok(());
    }

    let password = hash(&CONFIGURATION.admin_password, DEFAULT_COST)?;

    match user_repository.find_by_email(&email) {
        Ok(mut user) => {
            user.role = ADMIN_ROLE.to_owned();
            user_repository.update(&user)?;
            log::info!("promoted existing user to admin: {email}");
        }
        Err(error) if error.is_not_found() => {
            user_repository.create(NewUser {
                id: Uuid::now_v7(),
                first_name: "Administrator".to_owned(),
                last_name: String::new(),
                email: email.clone(),
                phone: None,
                password,
                role: ADMIN_ROLE.to_owned(),
                auth_provider: None,
            })?;
            log::info!("default admin user created: {email}");
        }
        Err(error) => return Err(error.into()),
    }

    Ok(())
}
