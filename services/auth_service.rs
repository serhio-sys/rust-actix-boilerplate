use std::sync::Arc;

use bcrypt::{hash, verify, DEFAULT_COST};
use chrono::Utc;
use config::CONFIGURATION;
use diesel::result::Error as DieselError;
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use models::{
    requests::{AuthRequest, UserRequest},
    resources::{AuthenticatedUserResponse, UserResponse},
    session::Session,
    user::{normalize_phone, NewUser, GOOGLE_PROVIDER, USER_ROLE},
};
use repositories::{
    session_repository::SessionRepository, user_repository::UserRepository, RepositoryError,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::google_oauth::{GoogleOAuth, GoogleOAuthError};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Claims {
    pub user_id: Uuid,
    pub uuid: Uuid,
    pub exp: usize,
}

#[derive(Serialize, Deserialize)]
struct OAuthStateClaims {
    exp: usize,
}

#[derive(Debug, Error)]
pub enum AuthServiceError {
    #[error(transparent)]
    Repository(#[from] RepositoryError),
    #[error(transparent)]
    Bcrypt(#[from] bcrypt::BcryptError),
    #[error(transparent)]
    Jwt(#[from] jsonwebtoken::errors::Error),
    #[error(transparent)]
    OAuth(#[from] GoogleOAuthError),
    #[error("invalid email or password")]
    InvalidCredentials,
    #[error("user already exists with provided email")]
    UserAlreadyExists,
    #[error("google oauth is not configured")]
    OAuthNotConfigured,
    #[error("unknown oauth provider")]
    UnknownOAuthProvider,
}

#[derive(Clone)]
pub struct AuthService {
    user_repository: Arc<UserRepository>,
    session_repository: Arc<SessionRepository>,
    oauth: Option<Arc<GoogleOAuth>>,
}

impl AuthService {
    pub fn new(
        user_repository: Arc<UserRepository>,
        session_repository: Arc<SessionRepository>,
        oauth: Option<Arc<GoogleOAuth>>,
    ) -> Self {
        AuthService {
            user_repository,
            session_repository,
            oauth,
        }
    }

    pub fn register(
        &self,
        request: UserRequest,
    ) -> Result<AuthenticatedUserResponse, AuthServiceError> {
        let email = request.email.trim().to_lowercase();
        match self.user_repository.find_by_email(&email) {
            Ok(_) => return Err(AuthServiceError::UserAlreadyExists),
            Err(RepositoryError::Diesel(DieselError::NotFound)) => {}
            Err(error) => return Err(error.into()),
        }

        let id = Uuid::now_v7();
        let password = hash(&request.password, DEFAULT_COST)?;

        let user = self.user_repository.create(NewUser {
            id,
            first_name: request.first_name,
            last_name: request.last_name,
            email,
            phone: normalize_phone(request.phone),
            password,
            role: USER_ROLE.to_owned(),
            auth_provider: None,
        })?;
        let token = self.generate_token(user.id)?;

        Ok(AuthenticatedUserResponse {
            user: UserResponse::from(&user),
            token,
        })
    }

    pub fn login(
        &self,
        request: AuthRequest,
    ) -> Result<AuthenticatedUserResponse, AuthServiceError> {
        let identity = request.identify.trim();
        let email = identity.to_lowercase();
        let user = match self.user_repository.find_by_identity(identity, &email) {
            Ok(user) => user,
            Err(RepositoryError::Diesel(DieselError::NotFound)) => {
                return Err(AuthServiceError::InvalidCredentials)
            }
            Err(error) => return Err(error.into()),
        };

        if !verify(&request.password, &user.password)? {
            return Err(AuthServiceError::InvalidCredentials);
        }

        let token = self.generate_token(user.id)?;
        Ok(AuthenticatedUserResponse {
            user: UserResponse::from(&user),
            token,
        })
    }

    pub fn oauth_url(&self, provider: &str) -> Result<String, AuthServiceError> {
        if provider != GOOGLE_PROVIDER {
            return Err(AuthServiceError::UnknownOAuthProvider);
        }

        let oauth = self
            .oauth
            .as_ref()
            .ok_or(AuthServiceError::OAuthNotConfigured)?;
        let state = self.generate_oauth_state()?;

        Ok(oauth.auth_url(&state))
    }

    pub async fn oauth_login(
        &self,
        code: &str,
        state: &str,
    ) -> Result<AuthenticatedUserResponse, AuthServiceError> {
        let oauth = self
            .oauth
            .as_ref()
            .ok_or(AuthServiceError::OAuthNotConfigured)?;

        self.validate_oauth_state(state)?;

        let token = oauth.exchange(code).await?;
        let info = oauth.user_info(&token.access_token).await?;
        let email = info.email.trim().to_lowercase();

        let user = match self
            .user_repository
            .find_by_email_and_provider(&email, GOOGLE_PROVIDER)
        {
            Ok(user) => user,
            Err(error) if error.is_not_found() => {
                let (first_name, last_name) = split_name(info.name.as_deref().unwrap_or(""));
                let password = hash(Uuid::now_v7().to_string(), DEFAULT_COST)?;

                self.user_repository.create(NewUser {
                    id: Uuid::now_v7(),
                    first_name,
                    last_name,
                    email,
                    phone: None,
                    password,
                    role: USER_ROLE.to_owned(),
                    auth_provider: Some(GOOGLE_PROVIDER.to_owned()),
                })?
            }
            Err(error) => return Err(error.into()),
        };

        let token = self.generate_token(user.id)?;
        Ok(AuthenticatedUserResponse {
            user: UserResponse::from(&user),
            token,
        })
    }

    pub fn logout(&self, session: &Session) -> Result<(), RepositoryError> {
        self.session_repository
            .delete(session.user_id, session.uuid)?;
        Ok(())
    }

    pub fn check(&self, claims: &Claims) -> Result<bool, RepositoryError> {
        self.session_repository.exists(claims.user_id, claims.uuid)
    }

    pub fn decode_token(&self, token: &str) -> Result<Claims, jsonwebtoken::errors::Error> {
        let data = decode::<Claims>(
            token,
            &DecodingKey::from_secret(CONFIGURATION.jwt_secret.as_bytes()),
            &Validation::default(),
        )?;
        Ok(data.claims)
    }

    fn generate_token(&self, user_id: Uuid) -> Result<String, AuthServiceError> {
        let session = self.session_repository.save(&Session {
            user_id,
            uuid: Uuid::now_v7(),
        })?;

        let claims = Claims {
            user_id: session.user_id,
            uuid: session.uuid,
            exp: (Utc::now().timestamp() + CONFIGURATION.jwt_ttl as i64) as usize,
        };

        Ok(encode(
            &Header::default(),
            &claims,
            &EncodingKey::from_secret(CONFIGURATION.jwt_secret.as_bytes()),
        )?)
    }

    fn generate_oauth_state(&self) -> Result<String, AuthServiceError> {
        let claims = OAuthStateClaims {
            exp: (Utc::now().timestamp() + 600) as usize,
        };

        Ok(encode(
            &Header::default(),
            &claims,
            &EncodingKey::from_secret(CONFIGURATION.jwt_secret.as_bytes()),
        )?)
    }

    fn validate_oauth_state(&self, state: &str) -> Result<(), AuthServiceError> {
        decode::<OAuthStateClaims>(
            state,
            &DecodingKey::from_secret(CONFIGURATION.jwt_secret.as_bytes()),
            &Validation::default(),
        )?;
        Ok(())
    }
}

fn split_name(name: &str) -> (String, String) {
    let mut parts = name.split_whitespace();
    let first_name = parts.next().unwrap_or_default().to_owned();
    let last_name = parts.collect::<Vec<_>>().join(" ");
    (first_name, last_name)
}

#[cfg(test)]
mod tests {
    use super::split_name;

    #[test]
    fn splits_a_full_name() {
        assert_eq!(
            split_name("John Ronald Doe"),
            ("John".to_owned(), "Ronald Doe".to_owned())
        );
        assert_eq!(split_name("Prince"), ("Prince".to_owned(), String::new()));
        assert_eq!(split_name("  "), (String::new(), String::new()));
    }
}
