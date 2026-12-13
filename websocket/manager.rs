use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
};

use models::websocket::ServerMessage;
use serde_json::Value;
use tokio::sync::mpsc;
use uuid::Uuid;

pub const SEND_QUEUE_SIZE: usize = 64;

pub type Topics = Arc<Mutex<HashSet<String>>>;

struct Client {
    id: Uuid,
    sender: mpsc::Sender<ServerMessage>,
    topics: Topics,
}

#[derive(Clone, Default)]
pub struct Manager {
    clients: Arc<Mutex<HashMap<Uuid, Client>>>,
}

pub fn channel() -> (mpsc::Sender<ServerMessage>, mpsc::Receiver<ServerMessage>) {
    mpsc::channel(SEND_QUEUE_SIZE)
}

impl Manager {
    /// Register a connection, replacing the user's previous one. The replaced
    /// connection drops out of its receive loop when the old sender is dropped.
    pub fn add(&self, user_id: Uuid, sender: mpsc::Sender<ServerMessage>, topics: Topics) -> Uuid {
        let id = Uuid::now_v7();
        self.lock().insert(user_id, Client { id, sender, topics });
        id
    }

    pub fn remove(&self, user_id: Uuid, client_id: Uuid) {
        let mut clients = self.lock();
        if clients
            .get(&user_id)
            .is_some_and(|client| client.id == client_id)
        {
            clients.remove(&user_id);
        }
    }

    pub fn publish_to_user(&self, user_id: Uuid, topic: &str, event: &str, data: Value) -> bool {
        let mut clients = self.lock();
        let Some(client) = clients.get(&user_id) else {
            return false;
        };

        if !client.topics.lock().unwrap().contains(topic) {
            return false;
        }

        let message = ServerMessage {
            topic: Some(topic.to_owned()),
            event: event.to_owned(),
            data: Some(data),
        };

        if client.sender.try_send(message).is_ok() {
            true
        } else {
            log::warn!("websocket client {user_id} is too slow, disconnecting");
            clients.remove(&user_id);
            false
        }
    }

    pub fn publish_to_users(&self, topic: &str, event: &str, data: Value) {
        let mut clients = self.lock();
        let mut slow = Vec::new();

        for (user_id, client) in clients.iter() {
            if !client.topics.lock().unwrap().contains(topic) {
                continue;
            }

            let message = ServerMessage {
                topic: Some(topic.to_owned()),
                event: event.to_owned(),
                data: Some(data.clone()),
            };

            if client.sender.try_send(message).is_err() {
                slow.push(*user_id);
            }
        }

        for user_id in slow {
            log::warn!("websocket client {user_id} is too slow, disconnecting");
            clients.remove(&user_id);
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<Uuid, Client>> {
        self.clients.lock().unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn publishes_only_to_subscribed_clients() {
        let manager = Manager::default();
        let (sender, mut receiver) = channel();
        let topics: Topics = Arc::default();
        let user_id = Uuid::now_v7();

        manager.add(user_id, sender, Arc::clone(&topics));

        assert!(!manager.publish_to_user(user_id, "example_topic", "event", json!({})));
        assert!(receiver.try_recv().is_err());

        topics.lock().unwrap().insert("example_topic".to_owned());

        assert!(manager.publish_to_user(user_id, "example_topic", "event", json!({"ok": true})));
        let message = receiver.try_recv().unwrap();
        assert_eq!(message.event, "event");
        assert_eq!(message.topic.as_deref(), Some("example_topic"));
    }
}
