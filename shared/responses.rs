use std::collections::HashMap;

use actix_web::{http::StatusCode, HttpResponse};
use serde::Serialize;
use utoipa::ToSchema;

#[derive(Serialize, ToSchema)]
pub struct ErrorResponse {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_errors: Option<HashMap<String, Vec<String>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl ErrorResponse {
    pub fn new_error(error: impl Into<String>) -> Self {
        ErrorResponse {
            field_errors: None,
            error: Some(error.into()),
        }
    }

    pub fn new_field_errors(field_errors: HashMap<String, Vec<String>>) -> Self {
        ErrorResponse {
            field_errors: Some(field_errors),
            error: None,
        }
    }
}

pub fn error_response(status: StatusCode, message: impl Into<String>) -> HttpResponse {
    HttpResponse::build(status).json(ErrorResponse::new_error(message))
}
