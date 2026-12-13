use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const EXAMPLE_TOPIC: &str = "example_topic";

#[derive(Debug, Deserialize)]
pub struct ClientMessage {
    pub action: String,
    pub topic: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ServerMessage {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub topic: Option<String>,
    pub event: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}
