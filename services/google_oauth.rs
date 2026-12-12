use std::time::Duration;

use config::OAuthConfig;
use reqwest::Client;
use serde::Deserialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum GoogleOAuthError {
    #[error(transparent)]
    Http(#[from] reqwest::Error),
    #[error("google rejected the request: {0}")]
    Rejected(String),
}

#[derive(Debug, Deserialize)]
pub struct GoogleToken {
    pub access_token: String,
}

#[derive(Debug, Deserialize)]
pub struct GoogleUserInfo {
    pub email: String,
    pub name: Option<String>,
}

#[derive(Clone)]
pub struct GoogleOAuth {
    config: OAuthConfig,
    client: Client,
}

impl GoogleOAuth {
    pub fn new(config: OAuthConfig) -> Result<Self, GoogleOAuthError> {
        Ok(GoogleOAuth {
            config,
            client: Client::builder().timeout(Duration::from_secs(10)).build()?,
        })
    }

    pub fn auth_url(&self, state: &str) -> String {
        let mut url = reqwest::Url::parse("https://accounts.google.com/o/oauth2/v2/auth")
            .expect("static Google OAuth URL");

        url.query_pairs_mut()
            .append_pair("client_id", &self.config.google_client_id)
            .append_pair("redirect_uri", &self.config.google_callback_url)
            .append_pair("response_type", "code")
            .append_pair("scope", "openid email profile")
            .append_pair("state", state);

        url.to_string()
    }

    pub async fn exchange(&self, code: &str) -> Result<GoogleToken, GoogleOAuthError> {
        let response = self
            .client
            .post("https://oauth2.googleapis.com/token")
            .form(&[
                ("code", code),
                ("client_id", self.config.google_client_id.as_str()),
                ("client_secret", self.config.google_client_secret.as_str()),
                ("redirect_uri", self.config.google_callback_url.as_str()),
                ("grant_type", "authorization_code"),
            ])
            .send()
            .await?;

        if !response.status().is_success() {
            return Err(GoogleOAuthError::Rejected(response.text().await?));
        }

        Ok(response.json().await?)
    }

    pub async fn user_info(&self, access_token: &str) -> Result<GoogleUserInfo, GoogleOAuthError> {
        let response = self
            .client
            .get("https://www.googleapis.com/oauth2/v2/userinfo")
            .bearer_auth(access_token)
            .send()
            .await?;

        if !response.status().is_success() {
            return Err(GoogleOAuthError::Rejected(response.text().await?));
        }

        Ok(response.json().await?)
    }
}
