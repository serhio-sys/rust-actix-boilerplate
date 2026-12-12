use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EmailJob {
    pub to: String,
    pub subject: String,
    pub template: String,
    pub object: Value,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WelcomeBody {
    pub name: String,
}
