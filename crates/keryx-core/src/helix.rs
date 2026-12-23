//! Minimal Twitch Helix REST client for keryx.
//!
//! Endpoints used:
//! - `GET  /helix/users` — resolve the authenticated broadcaster
//! - `POST /helix/eventsub/subscriptions` — bind a subscription to an
//!   EventSub WebSocket session
//!
//! Every request carries `Authorization: Bearer <token>` and `Client-Id`.
//! On HTTP 401 the access token is refreshed once and the request retried.

use twitch_auth::Account;

const API_BASE: &str = "https://api.twitch.tv/helix";

/// A Twitch user (subset of the Helix response).
#[derive(Debug, Clone)]
pub struct User {
    pub login: String,
    pub id: String,
}

enum CallError {
    Unauthorized,
    Other(String),
}

/// Helix API client bound to the broadcaster account.
pub struct Helix {
    http: reqwest::Client,
    client_id: String,
}

impl Helix {
    pub fn new(client_id: String) -> Self {
        Self {
            http: reqwest::Client::new(),
            client_id,
        }
    }

    /// Executes a Helix request, refreshing the token once on HTTP 401.
    async fn call(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<&serde_json::Value>,
    ) -> Result<serde_json::Value, String> {
        let token = crate::auth::valid_token().await?;
        match self.do_call(&token, method.clone(), path, body).await {
            Ok(v) => Ok(v),
            Err(CallError::Unauthorized) => {
                tracing::warn!("Helix 401 on {path} — refreshing token and retrying once");
                let new = twitch_auth::refresh_async(Account::Broadcaster)
                    .await
                    .map_err(|e| e.to_string())?;
                self.do_call(&new.access_token, method, path, body)
                    .await
                    .map_err(|e| match e {
                        CallError::Unauthorized => "still unauthorized after token refresh".into(),
                        CallError::Other(msg) => msg,
                    })
            }
            Err(CallError::Other(msg)) => Err(msg),
        }
    }

    async fn do_call(
        &self,
        token: &str,
        method: reqwest::Method,
        path: &str,
        body: Option<&serde_json::Value>,
    ) -> Result<serde_json::Value, CallError> {
        let url = format!("{API_BASE}{path}");
        let mut req = self
            .http
            .request(method, &url)
            .bearer_auth(token)
            .header("Client-Id", self.client_id.as_str());
        if let Some(body) = body {
            req = req.json(body);
        }
        let resp = req
            .send()
            .await
            .map_err(|e| CallError::Other(format!("request failed: {e}")))?;

        let status = resp.status();
        if status == reqwest::StatusCode::UNAUTHORIZED {
            return Err(CallError::Unauthorized);
        }
        if !status.is_success() {
            let text = resp.text().await.unwrap_or_default();
            return Err(CallError::Other(format!("HTTP {status}: {text}")));
        }
        if resp.content_length() == Some(0) {
            return Ok(serde_json::Value::Null);
        }
        resp.json::<serde_json::Value>()
            .await
            .map_err(|e| CallError::Other(format!("response is not valid JSON: {e}")))
    }

    /// Resolves the authenticated user (`GET /helix/users`).
    pub async fn get_me(&self) -> Result<User, String> {
        let v = self.call(reqwest::Method::GET, "/users", None).await?;
        let user = v
            .get("data")
            .and_then(|d| d.get(0))
            .ok_or("no user in /helix/users response")?;
        let login = user
            .get("login")
            .and_then(|l| l.as_str())
            .ok_or("no login in user response")?
            .to_string();
        let id = user
            .get("id")
            .and_then(|i| i.as_str())
            .ok_or("no id in user response")?
            .to_string();
        Ok(User { login, id })
    }

    /// Creates an EventSub subscription bound to a WebSocket session.
    /// `version` is the EventSub event version (e.g. "1", "2" for follow).
    pub async fn create_eventsub_websocket_subscription(
        &self,
        event_type: &str,
        version: &str,
        condition: &serde_json::Value,
        session_id: &str,
    ) -> Result<String, String> {
        let body = serde_json::json!({
            "type": event_type,
            "version": version,
            "condition": condition,
            "transport": {
                "method": "websocket",
                "session_id": session_id,
            },
        });
        let v = self
            .call(
                reqwest::Method::POST,
                "/eventsub/subscriptions",
                Some(&body),
            )
            .await?;
        let id = v
            .get("data")
            .and_then(|d| d.get(0))
            .and_then(|s| s.get("id"))
            .and_then(|i| i.as_str())
            .ok_or("no subscription id in response")?
            .to_string();
        Ok(id)
    }

    /// Deletes one subscription by id (`DELETE /helix/eventsub/subscriptions?id=...`).
    ///
    /// Only ever called with an id this process recorded as its own. Deleting
    /// a subscription that merely looks abandoned cuts the live feed of every
    /// other bot listening to the same channel, and every websocket subscription
    /// holds a slot in the transport budget the whole app shares.
    pub async fn delete_eventsub_subscription(&self, id: &str) -> Result<(), String> {
        self.call(
            reqwest::Method::DELETE,
            &format!("/eventsub/subscriptions?id={id}"),
            None,
        )
        .await?;
        Ok(())
    }
}
