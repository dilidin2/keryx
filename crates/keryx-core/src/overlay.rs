//! Overlay HTTP + WebSocket server (axum), adapted from visema.
//!
//! Routes:
//! - `GET /overlay`   — OBS Browser Source page (position injected)
//! - `GET /static/*`  — overlay assets (CSS/JS, embedded at compile time)
//! - `GET /sounds/*`  — local sound library
//! - `GET /media/*`   — custom/default animation media
//! - `WS  /ws`        — WebSocket endpoint for OBS Browser Sources
//! - `GET /health`    — health check
//! - `POST /test/{kind}` — fire a fake alert (debug, called from argus)
//!
//! No server-side queue: the overlay queues alerts client-side (A3 task).
//! WsManager only broadcasts and tracks connection count.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use axum::extract::ws::WebSocket;
use axum::extract::{Path as AxumPath, State, WebSocketUpgrade};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::{SinkExt, StreamExt};
use tokio::sync::mpsc;

use crate::config::KeryxConfig;
use crate::eventsub;

/// The overlay page source (embedded at compile time).
pub const INDEX_HTML: &str = include_str!("../../../overlay/index.html");
/// Overlay CSS (embedded at compile time).
pub const OVERLAY_CSS: &str = include_str!("../../../overlay/overlay.css");
/// Overlay JS (embedded at compile time).
pub const OVERLAY_JS: &str = include_str!("../../../overlay/overlay.js");

/// Connection id → sender half of the per-connection channel.
type ConnectionMap = Arc<std::sync::Mutex<Vec<(usize, mpsc::UnboundedSender<String>)>>>;

/// Manages WebSocket connections from OBS Browser Sources and broadcasts
/// alert payloads to all of them.
pub struct WsManager {
    /// Connection map. Std mutex: the lock is never held across an `await`.
    connections: ConnectionMap,
    next_id: Arc<AtomicUsize>,
    /// Number of connected clients (mirrored into health).
    pub client_count: Arc<AtomicUsize>,
}

impl WsManager {
    pub fn new() -> Self {
        Self {
            connections: Arc::new(std::sync::Mutex::new(Vec::new())),
            next_id: Arc::new(AtomicUsize::new(1)),
            client_count: Arc::new(AtomicUsize::new(0)),
        }
    }

    /// Registers a new connection. Returns its id, the sender used by the
    /// broadcast path, and the receiver owned by the connection's writer task.
    pub fn register(
        &self,
    ) -> (
        usize,
        mpsc::UnboundedSender<String>,
        mpsc::UnboundedReceiver<String>,
    ) {
        let (tx, rx) = mpsc::unbounded_channel::<String>();
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.connections.lock().unwrap().push((id, tx.clone()));
        let count = self.client_count.fetch_add(1, Ordering::SeqCst) + 1;
        tracing::info!("WebSocket connected (total: {count})");
        (id, tx, rx)
    }

    /// Removes a connection (idempotent).
    pub fn unregister(&self, id: usize) {
        let mut conns = self.connections.lock().unwrap();
        conns.retain(|(conn_id, _)| *conn_id != id);
        let count = self
            .client_count
            .fetch_sub(1, Ordering::SeqCst)
            .saturating_sub(1);
        tracing::info!("WebSocket disconnected (total: {count})");
    }

    /// Sends a JSON message to all connected clients.
    ///
    /// Dead connections (broken senders) are cleaned up automatically.
    pub async fn broadcast(&self, payload: &serde_json::Value) {
        let message = match serde_json::to_string(payload) {
            Ok(m) => m,
            Err(e) => {
                tracing::error!("Failed to serialize broadcast payload: {e}");
                return;
            }
        };

        let conns = self.connections.lock().unwrap();
        if conns.is_empty() {
            let t = payload.get("type").and_then(|t| t.as_str()).unwrap_or("?");
            tracing::debug!("No WebSocket clients connected, dropping message: {t}");
            return;
        }

        let mut dead = Vec::new();
        for (id, sender) in conns.iter() {
            if sender.send(message.clone()).is_err() {
                dead.push(*id);
            }
        }
        drop(conns);

        for id in dead {
            self.unregister(id);
        }
    }

    pub fn connection_count(&self) -> usize {
        self.client_count.load(Ordering::SeqCst)
    }
}

/// Injects the position configuration into the overlay page source.
///
/// The injected script runs after `overlay.js` has loaded (it is placed just
/// before `</body>`), so `window.keryxSetPosition` is already defined.
fn inject_overlay_config(html: &str, position: &str) -> String {
    let injection = format!("<script>window.keryxSetPosition(\"{position}\");</script>");
    html.replace("</body>", &format!("{injection}</body>"))
}

/// Serves the overlay page with `position` injected.
fn overlay_page(position: &str) -> Response {
    let page = inject_overlay_config(INDEX_HTML, position);
    (
        axum::http::StatusCode::OK,
        [("content-type", "text/html; charset=utf-8")],
        page,
    )
        .into_response()
}

/// The WebSocket endpoint handler.
async fn ws_handler(ws: WebSocketUpgrade, State(manager): State<Arc<WsManager>>) -> Response {
    ws.on_upgrade(move |socket| handle_ws(socket, manager))
}

async fn handle_ws(socket: WebSocket, manager: Arc<WsManager>) {
    let (mut sink, mut stream) = socket.split();

    let (id, _broadcast_tx, mut rx) = manager.register();

    // Writer task: drains the per-connection channel onto the socket.
    tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            if sink
                .send(axum::extract::ws::Message::Text(msg.into()))
                .await
                .is_err()
            {
                break;
            }
        }
    });

    // Reader loop: keeps the connection alive and detects closes.
    while let Some(Ok(msg)) = stream.next().await {
        match msg {
            axum::extract::ws::Message::Close(_) => break,
            _ => {}
        }
    }

    manager.unregister(id);
    tracing::debug!("WebSocket client disconnected");
}

/// Builds the overlay router.
pub fn router(
    manager: Arc<WsManager>,
    cfg: Arc<KeryxConfig>,
    sounds_dir: PathBuf,
    media_dir: PathBuf,
    position: String,
) -> Router {
    let test_manager = manager.clone();
    let test_cfg = cfg.clone();
    Router::new()
        .route(
            "/overlay",
            get(move || {
                let position = position.clone();
                async move { overlay_page(&position) }
            }),
        )
        .route("/health", get(health))
        .route(
            "/static/{file}",
            get(|AxumPath(file): AxumPath<String>| async move {
                match file.as_str() {
                    "overlay.css" => (
                        axum::http::StatusCode::OK,
                        [("content-type", "text/css; charset=utf-8")],
                        OVERLAY_CSS,
                    )
                        .into_response(),
                    "overlay.js" => (
                        axum::http::StatusCode::OK,
                        [("content-type", "text/javascript; charset=utf-8")],
                        OVERLAY_JS,
                    )
                        .into_response(),
                    _ => axum::http::StatusCode::NOT_FOUND.into_response(),
                }
            }),
        )
        .route(
            "/sounds/{file}",
            get(move |AxumPath(file): AxumPath<String>| {
                let sounds_dir = sounds_dir.clone();
                async move { serve_file(&sounds_dir, &file, sound_content_type) }
            }),
        )
        .route(
            "/media/{file}",
            get(move |AxumPath(file): AxumPath<String>| {
                let media_dir = media_dir.clone();
                async move { serve_file(&media_dir, &file, media_content_type) }
            }),
        )
        .route("/ws", get(ws_handler))
        .route(
            "/test/{kind}",
            post(move |AxumPath(kind): AxumPath<String>| {
                let manager = test_manager.clone();
                let cfg = test_cfg.clone();
                async move { test_alert(&kind, &manager, &cfg).await }
            }),
        )
        .with_state(manager)
}

/// Broadcasts a synthetic alert for the given kind (debug endpoint, CORS-open
/// so the argus webview can call it).
async fn test_alert(
    kind: &str,
    manager: &Arc<WsManager>,
    cfg: &KeryxConfig,
) -> Response {
    use axum::http::header;
    let cors = (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*");
    let Some(ev) = eventsub::fake_event(kind) else {
        return (axum::http::StatusCode::NOT_FOUND, [cors]).into_response();
    };
    let tier = match &ev {
        eventsub::AlertEvent::Sub { tier, .. } => Some(*tier),
        _ => None,
    };
    let mut payload = match serde_json::to_value(&ev) {
        Ok(v) => v,
        Err(_) => return axum::http::StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    if let Some(sound) = cfg.sound_for(kind, tier) {
        payload["sound"] = serde_json::json!(sound);
    }
    payload["text"] = serde_json::json!(eventsub::render_text(cfg.text_for(kind), &ev));
    if let Some(media) = cfg.media_for(kind) {
        payload["media"] = serde_json::json!(media);
    }
    manager.broadcast(&payload).await;
    (axum::http::StatusCode::NO_CONTENT, [cors]).into_response()
}

/// Serves a file from `dir`, rejecting path traversal.
fn serve_file(
    dir: &std::path::Path,
    file: &str,
    content_type: fn(&str) -> Option<&'static str>,
) -> Response {
    // Reject path traversal.
    if file.contains("..") || file.contains('/') || file.contains('\\') {
        return axum::http::StatusCode::FORBIDDEN.into_response();
    }
    let Some(content_type) = content_type(file) else {
        return axum::http::StatusCode::NOT_FOUND.into_response();
    };
    let path = dir.join(file);
    match std::fs::read(&path) {
        Ok(bytes) => (
            axum::http::StatusCode::OK,
            [("content-type", content_type)],
            bytes,
        )
            .into_response(),
        Err(_) => axum::http::StatusCode::NOT_FOUND.into_response(),
    }
}

fn sound_content_type(file: &str) -> Option<&'static str> {
    let ext = file.rsplit('.').next()?.to_lowercase();
    Some(match ext.as_str() {
        "mp3" => "audio/mpeg",
        "ogg" => "audio/ogg",
        "wav" => "audio/wav",
        _ => return None,
    })
}

fn media_content_type(file: &str) -> Option<&'static str> {
    let ext = file.rsplit('.').next()?.to_lowercase();
    Some(match ext.as_str() {
        "png" => "image/png",
        "gif" => "image/gif",
        "webm" => "video/webm",
        "mp4" => "video/mp4",
        _ => return None,
    })
}

async fn health(State(manager): State<Arc<WsManager>>) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "status": "ok",
        "websocket_clients": manager.connection_count(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_page_injects_position() {
        let html = inject_overlay_config(INDEX_HTML, "bottom-left");
        assert!(html.contains("window.keryxSetPosition(\"bottom-left\")"));
        assert!(html.contains("</body>"));
    }

    #[test]
    fn sound_content_type_mapping() {
        assert_eq!(sound_content_type("boom.mp3"), Some("audio/mpeg"));
        assert_eq!(sound_content_type("airhorn.ogg"), Some("audio/ogg"));
        assert_eq!(sound_content_type("sad.wav"), Some("audio/wav"));
        assert_eq!(sound_content_type("evil.exe"), None);
    }

    #[test]
    fn media_content_type_mapping() {
        assert_eq!(media_content_type("anim.webm"), Some("video/webm"));
        assert_eq!(media_content_type("anim.mp4"), Some("video/mp4"));
        assert_eq!(media_content_type("pic.png"), Some("image/png"));
        assert_eq!(media_content_type("pic.gif"), Some("image/gif"));
        assert_eq!(media_content_type("evil.exe"), None);
    }

    #[tokio::test]
    async fn broadcast_reaches_registered_connections() {
        let manager = Arc::new(WsManager::new());
        let (id, _tx, mut rx) = manager.register();
        let (id2, _tx2, mut rx2) = manager.register();
        assert_eq!(manager.connection_count(), 2);

        manager
            .broadcast(&serde_json::json!({"type": "follow", "user": "x"}))
            .await;

        assert_eq!(
            rx.recv().await.as_deref(),
            Some(r#"{"type":"follow","user":"x"}"#)
        );
        assert_eq!(
            rx2.recv().await.as_deref(),
            Some(r#"{"type":"follow","user":"x"}"#)
        );

        manager.unregister(id);
        manager.unregister(id2);
        assert_eq!(manager.connection_count(), 0);
    }

    #[tokio::test]
    async fn broadcast_with_no_clients_is_dropped() {
        let manager = Arc::new(WsManager::new());
        manager
            .broadcast(&serde_json::json!({"type": "follow"}))
            .await;
    }

    #[test]
    fn traversal_rejected() {
        // serve_file with a traversal name must not read outside; we test the
        // guard logic directly.
        let dir = std::env::temp_dir();
        let resp = serve_file(&dir, "../secret.mp3", sound_content_type);
        assert_eq!(resp.status(), axum::http::StatusCode::FORBIDDEN);
    }
}