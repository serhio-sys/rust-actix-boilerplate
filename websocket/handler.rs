use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
    time::Duration,
};

use actix_web::{rt, HttpResponse};
use actix_ws::{AggregatedMessage, Session, WebSocket};
use models::websocket::{ClientMessage, ServerMessage, EXAMPLE_TOPIC};
use serde_json::json;
use uuid::Uuid;

use super::manager::{channel, Manager, Topics};

const PING_INTERVAL: Duration = Duration::from_secs(30);

pub fn connect(user_id: Uuid, ws: WebSocket, manager: Manager) -> HttpResponse {
    let WebSocket {
        response,
        mut session,
        mut stream,
    } = ws;

    let (sender, mut receiver) = channel();
    let topics: Topics = Arc::new(Mutex::new(HashSet::new()));
    let client_id = manager.add(user_id, sender, Arc::clone(&topics));

    rt::spawn(async move {
        let mut ping = tokio::time::interval(PING_INTERVAL);

        loop {
            tokio::select! {
                message = receiver.recv() => {
                    let Some(message) = message else {
                        break;
                    };
                    let Ok(text) = serde_json::to_string(&message) else {
                        break;
                    };
                    if session.text(text).await.is_err() {
                        break;
                    }
                }
                _ = ping.tick() => {
                    if session.ping(b"").await.is_err() {
                        break;
                    }
                }
                message = stream.recv() => {
                    match message {
                        Some(Ok(AggregatedMessage::Text(text))) => {
                            handle_text(&text, &mut session, &topics).await;
                        }
                        Some(Ok(AggregatedMessage::Ping(bytes))) => {
                            let _ = session.pong(&bytes).await;
                        }
                        Some(Ok(AggregatedMessage::Close(reason))) => {
                            let _ = session.clone().close(reason).await;
                            break;
                        }
                        Some(Ok(_)) => {}
                        Some(Err(error)) => {
                            log::debug!("websocket protocol error: {error}");
                            break;
                        }
                        None => break,
                    }
                }
            }
        }

        manager.remove(user_id, client_id);
        let _ = session.close(None).await;
    });

    response
}

async fn handle_text(text: &str, session: &mut Session, topics: &Topics) {
    let message = match serde_json::from_str::<ClientMessage>(text) {
        Ok(message) => message,
        Err(error) => {
            send_error(session, &format!("invalid_message: {error}")).await;
            return;
        }
    };

    if message.topic != EXAMPLE_TOPIC {
        send_error(session, "unknown_topic").await;
        return;
    }

    match message.action.as_str() {
        "subscribe" => {
            topics.lock().unwrap().insert(message.topic);
        }
        "unsubscribe" => {
            topics.lock().unwrap().remove(&message.topic);
        }
        _ => send_error(session, "unknown_action").await,
    }
}

async fn send_error(session: &mut Session, message: &str) {
    let payload = ServerMessage {
        topic: None,
        event: "error".to_owned(),
        data: Some(json!({ "message": message })),
    };

    if let Ok(text) = serde_json::to_string(&payload) {
        let _ = session.text(text).await;
    }
}
