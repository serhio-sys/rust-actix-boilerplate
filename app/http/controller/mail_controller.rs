use std::sync::Arc;

use actix_web::{http::StatusCode, web, HttpResponse, Responder};
use models::queue::EmailJob;
use queue::RabbitMq;
use serde::Deserialize;
use serde_json::json;
use shared::responses::{error_response, ErrorResponse};
use validator::Validate;

use crate::http::requests::validate;

#[derive(Clone)]
pub struct MailController {
    queue: Option<Arc<RabbitMq>>,
}

impl MailController {
    pub fn new(queue: Option<Arc<RabbitMq>>) -> Self {
        MailController { queue }
    }

    pub fn queue(&self) -> Option<&Arc<RabbitMq>> {
        self.queue.as_ref()
    }
}

#[derive(Debug, Deserialize, Validate)]
pub struct SendMailQuery {
    #[validate(email(message = "Email must be a valid email address"))]
    pub email: String,
}

#[utoipa::path(
    post,
    path = "/api/mail/send",
    params(
        ("email" = String, Query, description = "Recipient email")
    ),
    responses(
        (status = 200, description = "Email queued"),
        (status = 400, description = "Invalid email", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 503, description = "Mail queue is not configured", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "mail"
)]
pub async fn send(
    controller: web::Data<MailController>,
    query: web::Query<SendMailQuery>,
) -> impl Responder {
    let query = match validate(query.into_inner()) {
        Ok(query) => query,
        Err(response) => return response,
    };

    let Some(queue) = controller.queue() else {
        return error_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "Mail queue is not configured",
        );
    };

    let job = EmailJob {
        to: query.email,
        subject: "Welcome".to_owned(),
        template: "welcome.html".to_owned(),
        object: json!({ "name": "Test Name" }),
    };

    match queue.publish_email(&job).await {
        Ok(()) => HttpResponse::Ok().finish(),
        Err(error) => {
            log::error!("failed to publish email: {error}");
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "Internal server error")
        }
    }
}
