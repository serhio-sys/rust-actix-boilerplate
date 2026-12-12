use utoipa::{
    openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme},
    Modify, OpenApi,
};

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Rust Actix Boilerplate API",
        version = "1.0.0",
        description = "Actix Web + Diesel + PostgreSQL boilerplate with JWT sessions."
    ),
    paths(
        crate::http::controller::auth_controller::register,
        crate::http::controller::auth_controller::login,
        crate::http::controller::auth_controller::logout,
        crate::http::controller::auth_controller::oauth_url,
        crate::http::controller::auth_controller::google_login,
        crate::http::controller::user_controller::find_all,
        crate::http::controller::user_controller::find_me,
        crate::http::controller::user_controller::update,
        crate::http::controller::user_controller::delete,
        crate::http::controller::user_controller::admin_find_all,
        crate::http::controller::user_controller::admin_find_by_id,
        crate::http::controller::user_controller::admin_create,
        crate::http::controller::user_controller::admin_update,
        crate::http::controller::user_controller::admin_delete,
        crate::http::controller::mail_controller::send
    ),
    components(
        schemas(
            models::requests::UserRequest,
            models::requests::UserUpdateRequest,
            models::requests::AdminUserCreateRequest,
            models::requests::AdminUserUpdateRequest,
            models::requests::AuthRequest,
            models::resources::UserResponse,
            models::resources::AuthenticatedUserResponse,
            models::resources::UserListResponse,
            shared::responses::ErrorResponse
        )
    ),
    modifiers(&SecurityAddon),
    tags(
        (name = "auth", description = "Registration and session endpoints"),
        (name = "users", description = "Authenticated user endpoints"),
        (name = "admin-users", description = "Admin user management endpoints"),
        (name = "mail", description = "Email queue endpoints")
    )
)]
pub struct ApiDoc;

struct SecurityAddon;

impl Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        if let Some(components) = openapi.components.as_mut() {
            components.add_security_scheme(
                "bearer_auth",
                SecurityScheme::Http(
                    HttpBuilder::new()
                        .scheme(HttpAuthScheme::Bearer)
                        .bearer_format("JWT")
                        .build(),
                ),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn documents_every_endpoint() {
        let document = ApiDoc::openapi();
        for path in [
            "/api/auth/register",
            "/api/auth/login",
            "/api/auth/logout",
            "/api/auth/oauth",
            "/api/auth/google/login",
            "/api/users",
            "/api/users/me",
            "/api/admin/users",
            "/api/admin/users/{id}",
            "/api/mail/send",
        ] {
            assert!(document.paths.paths.contains_key(path), "missing {path}");
        }
    }
}
