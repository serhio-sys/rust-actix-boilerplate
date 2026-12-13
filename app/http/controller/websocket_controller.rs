use actix_web::{http::StatusCode, web, HttpMessage, HttpRequest, Responder};
use actix_ws::WebSocket;
use models::user::User;
use shared::responses::error_response;
use websocket::manager::Manager;

#[derive(Clone)]
pub struct WebSocketController {
    manager: Manager,
}

impl WebSocketController {
    pub fn new(manager: Manager) -> Self {
        WebSocketController { manager }
    }
}

pub async fn connect(
    controller: web::Data<WebSocketController>,
    request: HttpRequest,
    ws: WebSocket,
) -> impl Responder {
    let Some(user) = request.extensions().get::<User>().cloned() else {
        return error_response(StatusCode::UNAUTHORIZED, "Not authenticated");
    };

    websocket::handler::connect(user.id, ws, controller.manager.clone())
}
