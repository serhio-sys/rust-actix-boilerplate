use std::collections::HashMap;

use actix_web::{http::StatusCode, HttpResponse};
use shared::responses::ErrorResponse;
use validator::{Validate, ValidationErrors};

/// Validate a request payload, turning failures into the API error response.
pub fn validate<T: Validate>(value: T) -> Result<T, HttpResponse> {
    match value.validate() {
        Ok(()) => Ok(value),
        Err(errors) => Err(HttpResponse::build(StatusCode::BAD_REQUEST)
            .json(ErrorResponse::new_field_errors(flatten(&errors)))),
    }
}

fn flatten(errors: &ValidationErrors) -> HashMap<String, Vec<String>> {
    errors
        .field_errors()
        .iter()
        .map(|(field, field_errors)| {
            let messages = field_errors
                .iter()
                .map(|error| {
                    error
                        .message
                        .as_deref()
                        .unwrap_or(error.code.as_ref())
                        .to_owned()
                })
                .collect();
            (field.to_string(), messages)
        })
        .collect()
}
