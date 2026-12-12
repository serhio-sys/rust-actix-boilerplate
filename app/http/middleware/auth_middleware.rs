use actix_web::{
    body::{BoxBody, MessageBody},
    dev::{ServiceRequest, ServiceResponse},
    http::StatusCode,
    middleware::Next,
    web, Error, HttpMessage, HttpResponse,
};
use models::user::{User, ADMIN_ROLE};
use serde::Deserialize;
use services::auth_service::Claims;
use shared::responses::error_response;

use crate::container::Container;

#[derive(Deserialize)]
struct TokenQuery {
    token: String,
}

pub fn authenticate(container: &Container, token: &str) -> Result<(User, Claims), HttpResponse> {
    let claims = container
        .services
        .auth_service
        .decode_token(token)
        .map_err(|_| error_response(StatusCode::UNAUTHORIZED, "Invalid or expired token"))?;

    match container.services.auth_service.check(&claims) {
        Ok(true) => {}
        Ok(false) => {
            return Err(error_response(
                StatusCode::UNAUTHORIZED,
                "Invalid or expired token",
            ))
        }
        Err(error) => {
            log::error!("failed to check session: {error}");
            return Err(error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Internal server error",
            ));
        }
    }

    let user = container
        .services
        .user_service
        .find_by_id(claims.user_id)
        .map_err(|error| {
            if error.is_not_found() {
                error_response(StatusCode::UNAUTHORIZED, "User from token no longer exists")
            } else {
                log::error!("failed to load authenticated user: {error}");
                error_response(StatusCode::INTERNAL_SERVER_ERROR, "Internal server error")
            }
        })?;

    Ok((user, claims))
}

pub async fn auth_middleware<B>(
    req: ServiceRequest,
    next: Next<B>,
) -> Result<ServiceResponse<BoxBody>, Error>
where
    B: MessageBody + 'static,
{
    let container = match get_container(&req) {
        Ok(container) => container,
        Err(response) => return Ok(req.into_response(response)),
    };

    let token = req
        .headers()
        .get("Authorization")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "));

    let Some(token) = token else {
        return Ok(req.into_response(error_response(
            StatusCode::UNAUTHORIZED,
            "Invalid or expired token",
        )));
    };

    let (user, claims) = match authenticate(&container, token) {
        Ok(auth) => auth,
        Err(response) => return Ok(req.into_response(response)),
    };

    req.extensions_mut().insert(user);
    req.extensions_mut().insert(claims);

    Ok(next.call(req).await?.map_into_boxed_body())
}

pub async fn admin_middleware<B>(
    req: ServiceRequest,
    next: Next<B>,
) -> Result<ServiceResponse<BoxBody>, Error>
where
    B: MessageBody + 'static,
{
    let Some(user) = req.extensions().get::<User>().cloned() else {
        return Ok(req.into_response(error_response(
            StatusCode::UNAUTHORIZED,
            "Not authenticated",
        )));
    };

    if user.role != ADMIN_ROLE {
        return Ok(req.into_response(error_response(StatusCode::FORBIDDEN, "Access denied")));
    }

    Ok(next.call(req).await?.map_into_boxed_body())
}

pub async fn ws_auth_middleware<B>(
    req: ServiceRequest,
    next: Next<B>,
) -> Result<ServiceResponse<BoxBody>, Error>
where
    B: MessageBody + 'static,
{
    let container = match get_container(&req) {
        Ok(container) => container,
        Err(response) => return Ok(req.into_response(response)),
    };

    let token = web::Query::<TokenQuery>::from_query(req.query_string())
        .map(|query| query.into_inner().token)
        .ok();

    let Some(token) = token else {
        return Ok(req.into_response(error_response(
            StatusCode::UNAUTHORIZED,
            "Invalid or expired token",
        )));
    };

    match authenticate(&container, &token) {
        Ok((user, _)) => {
            req.extensions_mut().insert(user);
            Ok(next.call(req).await?.map_into_boxed_body())
        }
        Err(response) => Ok(req.into_response(response)),
    }
}

fn get_container(req: &ServiceRequest) -> Result<web::Data<Container>, HttpResponse> {
    req.app_data::<web::Data<Container>>()
        .cloned()
        .ok_or_else(|| {
            log::error!("container is not registered as application data");
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "Internal server error")
        })
}
