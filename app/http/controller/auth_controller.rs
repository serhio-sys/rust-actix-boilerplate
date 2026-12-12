use std::sync::Arc;

use actix_web::{http::StatusCode, web, HttpMessage, HttpRequest, HttpResponse, Responder};
use models::{
    requests::{AuthRequest, OAuthCodeQuery, OAuthQuery, UserRequest},
    resources::AuthenticatedUserResponse,
    session::Session,
};
use services::auth_service::{AuthService, AuthServiceError, Claims};
use shared::responses::{error_response, ErrorResponse};

use crate::http::requests::validate;

#[derive(Clone)]
pub struct AuthController {
    auth_service: Arc<AuthService>,
}

impl AuthController {
    pub fn new(auth_service: Arc<AuthService>) -> Self {
        AuthController { auth_service }
    }

    pub fn register(
        &self,
        request: UserRequest,
    ) -> Result<AuthenticatedUserResponse, AuthServiceError> {
        self.auth_service.register(request)
    }

    pub fn login(
        &self,
        request: AuthRequest,
    ) -> Result<AuthenticatedUserResponse, AuthServiceError> {
        self.auth_service.login(request)
    }

    pub fn logout(&self, session: &Session) -> Result<(), AuthServiceError> {
        self.auth_service.logout(session)?;
        Ok(())
    }

    pub fn oauth_url(&self, provider: &str) -> Result<String, AuthServiceError> {
        self.auth_service.oauth_url(provider)
    }

    pub async fn google_login(
        &self,
        code: &str,
        state: &str,
    ) -> Result<AuthenticatedUserResponse, AuthServiceError> {
        self.auth_service.oauth_login(code, state).await
    }
}

fn auth_error(error: AuthServiceError) -> HttpResponse {
    match error {
        AuthServiceError::InvalidCredentials => {
            error_response(StatusCode::UNAUTHORIZED, "Invalid email or password")
        }
        AuthServiceError::UserAlreadyExists => error_response(
            StatusCode::CONFLICT,
            "User already exists with provided email or phone",
        ),
        AuthServiceError::Repository(ref error) if error.is_unique_violation() => error_response(
            StatusCode::CONFLICT,
            "User already exists with provided email or phone",
        ),
        other => {
            log::error!("auth error: {other}");
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "Internal server error")
        }
    }
}

fn oauth_error(error: AuthServiceError) -> HttpResponse {
    match error {
        AuthServiceError::OAuthNotConfigured => error_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "Google OAuth is not configured",
        ),
        AuthServiceError::UnknownOAuthProvider => {
            error_response(StatusCode::BAD_REQUEST, "Unknown OAuth provider")
        }
        AuthServiceError::Jwt(error) => {
            log::warn!("invalid OAuth state: {error}");
            error_response(StatusCode::BAD_REQUEST, "Invalid or expired OAuth state")
        }
        AuthServiceError::OAuth(error) => {
            log::error!("oauth provider error: {error}");
            error_response(StatusCode::BAD_GATEWAY, "OAuth provider error")
        }
        other => {
            log::error!("oauth error: {other}");
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "Internal server error")
        }
    }
}

#[utoipa::path(
    post,
    path = "/api/auth/register",
    request_body = UserRequest,
    responses(
        (status = 201, description = "User registered", body = AuthenticatedUserResponse),
        (status = 400, description = "Invalid payload", body = ErrorResponse),
        (status = 409, description = "Email already used", body = ErrorResponse)
    ),
    tag = "auth"
)]
pub async fn register(
    controller: web::Data<AuthController>,
    body: web::Json<UserRequest>,
) -> impl Responder {
    let body = match validate(body.into_inner()) {
        Ok(body) => body,
        Err(response) => return response,
    };

    match controller.register(body) {
        Ok(response) => HttpResponse::Created().json(response),
        Err(error) => auth_error(error),
    }
}

#[utoipa::path(
    post,
    path = "/api/auth/login",
    request_body = AuthRequest,
    responses(
        (status = 200, description = "Logged in", body = AuthenticatedUserResponse),
        (status = 400, description = "Invalid payload", body = ErrorResponse),
        (status = 401, description = "Invalid credentials", body = ErrorResponse)
    ),
    tag = "auth"
)]
pub async fn login(
    controller: web::Data<AuthController>,
    body: web::Json<AuthRequest>,
) -> impl Responder {
    let body = match validate(body.into_inner()) {
        Ok(body) => body,
        Err(response) => return response,
    };

    match controller.login(body) {
        Ok(response) => HttpResponse::Ok().json(response),
        Err(error) => auth_error(error),
    }
}

#[utoipa::path(
    post,
    path = "/api/auth/logout",
    responses(
        (status = 204, description = "Logged out"),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "auth"
)]
pub async fn logout(controller: web::Data<AuthController>, request: HttpRequest) -> impl Responder {
    let Some(claims) = request.extensions().get::<Claims>().cloned() else {
        return error_response(StatusCode::UNAUTHORIZED, "Not authenticated");
    };

    let session = Session {
        user_id: claims.user_id,
        uuid: claims.uuid,
    };

    match controller.logout(&session) {
        Ok(()) => HttpResponse::NoContent().finish(),
        Err(error) => {
            log::error!("logout error: {error}");
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "Internal server error")
        }
    }
}

#[utoipa::path(
    get,
    path = "/api/auth/oauth",
    params(
        ("authProvider" = String, Query, description = "OAuth provider (google)")
    ),
    responses(
        (status = 200, description = "OAuth login URL"),
        (status = 400, description = "Unknown provider", body = ErrorResponse),
        (status = 503, description = "OAuth is not configured", body = ErrorResponse)
    ),
    tag = "auth"
)]
pub async fn oauth_url(
    controller: web::Data<AuthController>,
    query: web::Query<OAuthQuery>,
) -> impl Responder {
    let query = match validate(query.into_inner()) {
        Ok(query) => query,
        Err(response) => return response,
    };

    match controller.oauth_url(&query.auth_provider) {
        Ok(url) => HttpResponse::Ok().json(url),
        Err(error) => oauth_error(error),
    }
}

#[utoipa::path(
    post,
    path = "/api/auth/google/login",
    params(
        ("code" = String, Query, description = "Authorization code from Google"),
        ("state" = String, Query, description = "Signed OAuth state")
    ),
    responses(
        (status = 200, description = "Logged in", body = AuthenticatedUserResponse),
        (status = 400, description = "Invalid state or payload", body = ErrorResponse),
        (status = 502, description = "OAuth provider error", body = ErrorResponse),
        (status = 503, description = "OAuth is not configured", body = ErrorResponse)
    ),
    tag = "auth"
)]
pub async fn google_login(
    controller: web::Data<AuthController>,
    query: web::Query<OAuthCodeQuery>,
) -> impl Responder {
    let query = match validate(query.into_inner()) {
        Ok(query) => query,
        Err(response) => return response,
    };

    match controller.google_login(&query.code, &query.state).await {
        Ok(response) => HttpResponse::Ok().json(response),
        Err(error) => oauth_error(error),
    }
}
