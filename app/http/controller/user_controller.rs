use std::sync::Arc;

use actix_web::{http::StatusCode, web, HttpMessage, HttpRequest, HttpResponse, Responder};
use models::{
    requests::{AdminUserCreateRequest, AdminUserUpdateRequest, UserUpdateRequest},
    resources::{UserListResponse, UserResponse},
    user::User,
};
use services::user_service::{UserService, UserServiceError};
use shared::responses::{error_response, ErrorResponse};
use uuid::Uuid;

use crate::http::requests::validate;

#[derive(Clone)]
pub struct UserController {
    user_service: Arc<UserService>,
}

impl UserController {
    pub fn new(user_service: Arc<UserService>) -> Self {
        UserController { user_service }
    }

    pub fn find_all(&self) -> Result<Vec<User>, UserServiceError> {
        Ok(self.user_service.find_all()?)
    }

    pub fn update(
        &self,
        user: &mut User,
        update_data: UserUpdateRequest,
    ) -> Result<User, UserServiceError> {
        self.user_service.update(user, update_data)
    }

    pub fn delete(&self, user: &User) -> Result<(), UserServiceError> {
        self.user_service.delete(user)
    }

    pub fn find_by_id(&self, user_id: Uuid) -> Result<User, UserServiceError> {
        self.user_service.find_by_id(user_id)
    }

    pub fn create_admin(&self, data: AdminUserCreateRequest) -> Result<User, UserServiceError> {
        self.user_service.create_admin(data)
    }

    pub fn admin_update(
        &self,
        user: &mut User,
        data: AdminUserUpdateRequest,
    ) -> Result<User, UserServiceError> {
        self.user_service.admin_update(user, data)
    }

    pub fn delete_by_id(&self, user_id: Uuid) -> Result<(), UserServiceError> {
        self.user_service.delete_by_id(user_id)
    }
}

fn user_error(error: UserServiceError) -> HttpResponse {
    match error {
        UserServiceError::UserAlreadyExists => error_response(
            StatusCode::CONFLICT,
            "User already exists with provided email or phone",
        ),
        UserServiceError::Repository(ref error) if error.is_not_found() => {
            error_response(StatusCode::NOT_FOUND, "User not found")
        }
        UserServiceError::Repository(ref error) if error.is_unique_violation() => error_response(
            StatusCode::CONFLICT,
            "User already exists with provided email or phone",
        ),
        UserServiceError::InvalidRole => {
            error_response(StatusCode::BAD_REQUEST, "Role must be one of: user, admin")
        }
        other => {
            log::error!("user error: {other}");
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "Internal server error")
        }
    }
}

#[utoipa::path(
    get,
    path = "/api/users",
    responses(
        (status = 200, description = "Users list", body = UserListResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "users"
)]
pub async fn find_all(controller: web::Data<UserController>) -> impl Responder {
    match controller.find_all() {
        Ok(users) => {
            let data: Vec<UserResponse> = users.iter().map(UserResponse::from).collect();
            HttpResponse::Ok().json(UserListResponse {
                total: data.len() as u64,
                data,
                page: 1,
            })
        }
        Err(error) => user_error(error),
    }
}

#[utoipa::path(
    get,
    path = "/api/users/me",
    responses(
        (status = 200, description = "Current user", body = UserResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "users"
)]
pub async fn find_me(request: HttpRequest) -> impl Responder {
    match request.extensions().get::<User>() {
        Some(user) => HttpResponse::Ok().json(UserResponse::from(user)),
        None => error_response(StatusCode::UNAUTHORIZED, "Not authenticated"),
    }
}

#[utoipa::path(
    patch,
    path = "/api/users/me",
    request_body = UserUpdateRequest,
    responses(
        (status = 200, description = "Updated user", body = UserResponse),
        (status = 400, description = "Invalid payload", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 409, description = "Email already used", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "users"
)]
pub async fn update(
    controller: web::Data<UserController>,
    request: HttpRequest,
    body: web::Json<UserUpdateRequest>,
) -> impl Responder {
    let body = match validate(body.into_inner()) {
        Ok(body) => body,
        Err(response) => return response,
    };

    let Some(mut user) = request.extensions().get::<User>().cloned() else {
        return error_response(StatusCode::UNAUTHORIZED, "Not authenticated");
    };

    match controller.update(&mut user, body) {
        Ok(user) => HttpResponse::Ok().json(UserResponse::from(&user)),
        Err(error) => user_error(error),
    }
}

#[utoipa::path(
    delete,
    path = "/api/users/me",
    responses(
        (status = 204, description = "User deleted"),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "users"
)]
pub async fn delete(controller: web::Data<UserController>, request: HttpRequest) -> impl Responder {
    let Some(user) = request.extensions().get::<User>().cloned() else {
        return error_response(StatusCode::UNAUTHORIZED, "Not authenticated");
    };

    match controller.delete(&user) {
        Ok(()) => HttpResponse::NoContent().finish(),
        Err(error) => user_error(error),
    }
}

#[utoipa::path(
    get,
    path = "/api/admin/users",
    responses(
        (status = 200, description = "Users list", body = UserListResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Admin access required", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin-users"
)]
pub async fn admin_find_all(controller: web::Data<UserController>) -> impl Responder {
    match controller.find_all() {
        Ok(users) => {
            let data: Vec<UserResponse> = users.iter().map(UserResponse::from).collect();
            HttpResponse::Ok().json(UserListResponse {
                total: data.len() as u64,
                data,
                page: 1,
            })
        }
        Err(error) => user_error(error),
    }
}

#[utoipa::path(
    get,
    path = "/api/admin/users/{id}",
    params(("id" = Uuid, Path, description = "User id")),
    responses(
        (status = 200, description = "User", body = UserResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Admin access required", body = ErrorResponse),
        (status = 404, description = "User not found", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin-users"
)]
pub async fn admin_find_by_id(
    controller: web::Data<UserController>,
    path: web::Path<Uuid>,
) -> impl Responder {
    match controller.find_by_id(path.into_inner()) {
        Ok(user) => HttpResponse::Ok().json(UserResponse::from(&user)),
        Err(error) => user_error(error),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/users",
    request_body = AdminUserCreateRequest,
    responses(
        (status = 201, description = "User created", body = UserResponse),
        (status = 400, description = "Invalid payload", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Admin access required", body = ErrorResponse),
        (status = 409, description = "Email already used", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin-users"
)]
pub async fn admin_create(
    controller: web::Data<UserController>,
    body: web::Json<AdminUserCreateRequest>,
) -> impl Responder {
    let body = match validate(body.into_inner()) {
        Ok(body) => body,
        Err(response) => return response,
    };

    match controller.create_admin(body) {
        Ok(user) => HttpResponse::Created().json(UserResponse::from(&user)),
        Err(error) => user_error(error),
    }
}

#[utoipa::path(
    patch,
    path = "/api/admin/users/{id}",
    params(("id" = Uuid, Path, description = "User id")),
    request_body = AdminUserUpdateRequest,
    responses(
        (status = 200, description = "User updated", body = UserResponse),
        (status = 400, description = "Invalid payload", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Admin access required", body = ErrorResponse),
        (status = 404, description = "User not found", body = ErrorResponse),
        (status = 409, description = "Email already used", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin-users"
)]
pub async fn admin_update(
    controller: web::Data<UserController>,
    path: web::Path<Uuid>,
    body: web::Json<AdminUserUpdateRequest>,
) -> impl Responder {
    let body = match validate(body.into_inner()) {
        Ok(body) => body,
        Err(response) => return response,
    };

    let mut user = match controller.find_by_id(path.into_inner()) {
        Ok(user) => user,
        Err(error) => return user_error(error),
    };

    match controller.admin_update(&mut user, body) {
        Ok(user) => HttpResponse::Ok().json(UserResponse::from(&user)),
        Err(error) => user_error(error),
    }
}

#[utoipa::path(
    delete,
    path = "/api/admin/users/{id}",
    params(("id" = Uuid, Path, description = "User id")),
    responses(
        (status = 204, description = "User deleted"),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Admin access required", body = ErrorResponse),
        (status = 404, description = "User not found", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin-users"
)]
pub async fn admin_delete(
    controller: web::Data<UserController>,
    path: web::Path<Uuid>,
) -> impl Responder {
    match controller.delete_by_id(path.into_inner()) {
        Ok(()) => HttpResponse::NoContent().finish(),
        Err(error) => user_error(error),
    }
}
