//! Twitch EventSub WebSocket client + payload normalization.
//!
//! Speaks the EventSub WebSocket protocol directly
//! (`wss://eventsub.wss.twitch.tv/ws`), same pattern as visema:
//!
//! 1. connect → receive `session_welcome` (session ID at
//!    `payload.session.id`)
//! 2. subscribe via REST `POST /helix/eventsub/subscriptions` with
//!    `transport.method = "websocket"` and the session ID
//! 3. events arrive as `notification` messages: type in
//!    `metadata.subscription_type`, data in `payload.event`, timestamp in
//!    `metadata.message_timestamp`
//!
//! `session_keepalive` messages arrive every ~10 seconds and are ignored.
//! When the connection drops, the caller reconnects and re-subscribes.
//!
//! Notifications are normalized into [`AlertEvent`], the contract WS schema.
//! Parsing is defensive: Twitch field shapes drift between event versions,
//! so every field has fallbacks.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use futures_util::StreamExt;
use serde::Serialize;
use tokio::sync::{mpsc, Notify};
use tokio_tungstenite::connect_async;

const EVENTSUB_WS_URL: &str = "wss://eventsub.wss.twitch.tv/ws";
const WELCOME_TIMEOUT: Duration = Duration::from_secs(10);

/// One prediction outcome.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Outcome {
    pub id: String,
    pub title: String,
    pub color: String,
    pub users: u64,
    pub channel_points: u64,
}

/// Normalized alert events (CONTRACT.md WS schema).
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum AlertEvent {
    Follow {
        user: String,
        display_name: String,
        ts: i64,
    },
    Sub {
        user: String,
        display_name: String,
        /// Tier in bits (1000/2000/3000); prime is normalized to 1000.
        tier: u32,
        is_gift: bool,
        ts: i64,
    },
    Raid {
        from_user: String,
        display_name: String,
        viewers: u64,
        ts: i64,
    },
    Cheer {
        user: String,
        display_name: String,
        bits: u64,
        is_anonymous: bool,
        message: String,
        ts: i64,
    },
    /// Raw chat message, only emitted by the wiring when it matches a
    /// configured trigger (see `Trigger::matches`).
    Chat {
        user: String,
        display_name: String,
        message: String,
        ts: i64,
    },
    Trigger {
        user: String,
        display_name: String,
        keyword: String,
        message: String,
        ts: i64,
    },
    Redeem {
        user: String,
        display_name: String,
        reward: String,
        prompt: String,
        ts: i64,
    },
    Ban {
        user: String,
        display_name: String,
        moderator: String,
        reason: String,
        is_permanent: bool,
        /// RFC3339 end time for timeouts, None for permanent bans.
        ends_at: Option<String>,
        ts: i64,
    },
    Unban {
        user: String,
        display_name: String,
        moderator: String,
        ts: i64,
    },
    Prediction {
        phase: String,
        title: String,
        winning_outcome_id: Option<String>,
        outcomes: Vec<Outcome>,
        ts: i64,
    },
}

// ---------------------------------------------------------------------------
// parsing helpers
// ---------------------------------------------------------------------------

fn s<'a>(v: &'a serde_json::Value, key: &str) -> Option<&'a str> {
    v.get(key)
        .and_then(|x| x.as_str())
        .filter(|s| !s.is_empty())
}

/// First non-empty string among the given (value, path) pairs, where path is
/// dotted (e.g. "user.login").
fn first_str(v: &serde_json::Value, keys: &[&str]) -> Option<String> {
    for k in keys {
        if let Some(x) = v.get(k).and_then(|x| x.as_str()).filter(|s| !s.is_empty()) {
            return Some(x.to_string());
        }
    }
    // dotted paths
    for k in keys {
        if k.contains('.') {
            let mut cur = v;
            let mut hit = None;
            for part in k.split('.') {
                cur = cur.get(part)?;
            }
            hit = cur
                .as_str()
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string());
            if hit.is_some() {
                return hit;
            }
        }
    }
    None
}

/// RFC3339 string -> unix seconds; falls back to now on parse failure.
fn ts_rfc3339(raw: Option<&str>) -> i64 {
    if let Some(raw) = raw {
        if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(raw) {
            return dt.timestamp();
        }
    }
    chrono::Utc::now().timestamp()
}

fn ts_of(event: &serde_json::Value, keys: &[&str], message_ts: Option<&str>) -> i64 {
    let raw = first_str(event, keys);
    ts_rfc3339(raw.as_deref().or(message_ts))
}

fn tier_of(event: &serde_json::Value) -> u32 {
    // tier arrives as string ("1000".."3000", "prime"); normalize to int.
    let raw = first_str(event, &["subscription.tier", "tier"]);
    match raw.as_deref() {
        Some("2000") => 2000,
        Some("3000") => 3000,
        Some("prime") => 1000,
        Some(other) => other.parse().unwrap_or(1000),
        None => 1000,
    }
}

fn outcomes_of(event: &serde_json::Value) -> Vec<Outcome> {
    event
        .get("outcomes")
        .and_then(|o| o.as_array())
        .map(|arr| {
            arr.iter()
                .map(|o| Outcome {
                    id: s(o, "id").unwrap_or_default().to_string(),
                    title: s(o, "title").unwrap_or_default().to_string(),
                    color: s(o, "color").unwrap_or("blue").to_string(),
                    users: o.get("users").and_then(|u| u.as_u64()).unwrap_or(0),
                    channel_points: o
                        .get("channel_points")
                        .and_then(|u| u.as_u64())
                        .unwrap_or(0),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Parses a `notification` into an [`AlertEvent`]. Returns None for unknown
/// types or malformed payloads.
pub fn parse_notification(
    subscription_type: &str,
    event: &serde_json::Value,
    message_ts: Option<&str>,
) -> Option<AlertEvent> {
    match subscription_type {
        "channel.follow" => Some(AlertEvent::Follow {
            user: first_str(event, &["user_login"])?,
            display_name: first_str(event, &["user_name", "user_login"])?,
            ts: ts_of(event, &["followed_at"], message_ts),
        }),
        "channel.subscribe" => Some(AlertEvent::Sub {
            user: first_str(event, &["user.login", "user_login", "user_name"])?,
            display_name: first_str(event, &["user.display_name", "user_name", "user.login"])?,
            tier: tier_of(event),
            is_gift: event
                .get("subscription")
                .and_then(|sub| sub.get("is_gift"))
                .and_then(|g| g.as_bool())
                .unwrap_or(false),
            ts: ts_of(event, &["timestamp"], message_ts),
        }),
        "channel.raid" => Some(AlertEvent::Raid {
            from_user: first_str(event, &["from_broadcaster_user_login"])?,
            display_name: first_str(
                event,
                &["from_broadcaster_user_name", "from_broadcaster_user_login"],
            )?,
            viewers: event
                .get("viewers")
                .and_then(|v| v.as_u64())
                .or_else(|| event.get("view_count").and_then(|v| v.as_u64()))
                .unwrap_or(0),
            ts: ts_of(event, &["timestamp"], message_ts),
        }),
        "channel.cheer" => {
            let anonymous = event
                .get("is_anonymous")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let login = first_str(event, &["user_login"]).unwrap_or_else(|| "anonymous".into());
            let name = first_str(event, &["user_name", "user_login"])
                .unwrap_or_else(|| "Anonymous".into());
            Some(AlertEvent::Cheer {
                user: if anonymous { "anonymous".into() } else { login },
                display_name: if anonymous { "Anonymous".into() } else { name },
                bits: event.get("bits").and_then(|v| v.as_u64()).unwrap_or(0),
                is_anonymous: anonymous,
                message: first_str(event, &["message"]).unwrap_or_default(),
                ts: ts_of(event, &["timestamp"], message_ts),
            })
        }
        "channel.chat.message" => Some(AlertEvent::Chat {
            user: first_str(event, &["chatter_user_login"])?,
            display_name: first_str(event, &["chatter_user_name", "chatter_user_login"])?,
            message: event
                .get("message")
                .and_then(|m| m.get("text"))
                .and_then(|t| t.as_str())
                .unwrap_or("")
                .to_string(),
            ts: ts_of(event, &["timestamp"], message_ts),
        }),
        "channel.channel_points_custom_reward_redemption.add" => Some(AlertEvent::Redeem {
            user: first_str(event, &["user_login"])?,
            display_name: first_str(event, &["user_name", "user_login"])?,
            reward: first_str(event, &["reward.title"]).unwrap_or_default(),
            prompt: first_str(event, &["user_input"]).unwrap_or_default(),
            ts: ts_of(event, &["redeemed_at"], message_ts),
        }),
        "channel.ban" => Some(AlertEvent::Ban {
            user: first_str(event, &["user_login"])?,
            display_name: first_str(event, &["user_name", "user_login"])?,
            moderator: first_str(event, &["moderator_login", "moderator_name"]).unwrap_or_default(),
            reason: first_str(event, &["reason"]).unwrap_or_default(),
            is_permanent: event
                .get("is_permanent")
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
            ends_at: first_str(event, &["ends_at"]),
            ts: ts_of(event, &["banned_at"], message_ts),
        }),
        "channel.unban" => Some(AlertEvent::Unban {
            user: first_str(event, &["user_login"])?,
            display_name: first_str(event, &["user_name", "user_login"])?,
            moderator: first_str(event, &["moderator_login", "moderator_name"]).unwrap_or_default(),
            ts: ts_of(event, &["unbanned_at"], message_ts),
        }),
        "channel.prediction.begin" | "channel.prediction.lock" | "channel.prediction.end" => {
            let phase = subscription_type
                .trim_start_matches("channel.prediction.")
                .to_string();
            Some(AlertEvent::Prediction {
                phase,
                title: first_str(event, &["title"]).unwrap_or_default(),
                winning_outcome_id: first_str(event, &["winning_outcome_id"]),
                outcomes: outcomes_of(event),
                ts: ts_of(event, &["timestamp"], message_ts),
            })
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// WebSocket session
// ---------------------------------------------------------------------------

/// A notification as delivered by Twitch: subscription type, event payload
/// and message timestamp.
pub struct Notification {
    pub subscription_type: String,
    pub event: serde_json::Value,
    pub message_ts: Option<String>,
}

/// A connected EventSub session.
pub struct EventSub {
    session_id: String,
    event_rx: mpsc::UnboundedReceiver<Notification>,
    connected: Arc<AtomicBool>,
    disconnected: Arc<Notify>,
}

impl EventSub {
    /// Connects to the EventSub WebSocket. Blocks until Twitch sends the
    /// `session_welcome` message.
    pub async fn connect() -> Result<Self, String> {
        let (ws, _resp) = connect_async(EVENTSUB_WS_URL)
            .await
            .map_err(|e| format!("EventSub WebSocket connect failed: {e}"))?;
        let (_ws_tx, ws_rx) = ws.split();

        let (event_tx, event_rx) = mpsc::unbounded_channel::<Notification>();
        let session_id: Arc<std::sync::Mutex<Option<String>>> =
            Arc::new(std::sync::Mutex::new(None));
        let welcome = Arc::new(Notify::new());
        let connected = Arc::new(AtomicBool::new(true));
        let disconnected = Arc::new(Notify::new());

        {
            let sid = Arc::clone(&session_id);
            let welcome = Arc::clone(&welcome);
            let connected = Arc::clone(&connected);
            let disconnected = Arc::clone(&disconnected);
            tokio::spawn(async move {
                let mut stream = ws_rx;
                while let Some(Ok(msg)) = stream.next().await {
                    let tokio_tungstenite::tungstenite::Message::Text(text) = msg else {
                        continue;
                    };
                    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else {
                        continue;
                    };
                    let msg_type = v
                        .get("metadata")
                        .and_then(|m| m.get("message_type"))
                        .and_then(|t| t.as_str())
                        .unwrap_or("");
                    match msg_type {
                        "session_welcome" => {
                            let value = v
                                .get("payload")
                                .and_then(|p| p.get("session"))
                                .and_then(|s| s.get("id"))
                                .and_then(|i| i.as_str());
                            if let Some(value) = value {
                                *sid.lock().unwrap() = Some(value.to_string());
                                welcome.notify_waiters();
                            }
                        }
                        "session_keepalive" => {}
                        "notification" => {
                            let sub_type = v
                                .get("metadata")
                                .and_then(|m| m.get("subscription_type"))
                                .and_then(|t| t.as_str())
                                .unwrap_or("")
                                .to_string();
                            let message_ts = v
                                .get("metadata")
                                .and_then(|m| m.get("message_timestamp"))
                                .and_then(|t| t.as_str())
                                .map(|t| t.to_string());
                            if let Some(e) = v.get("payload").and_then(|p| p.get("event")) {
                                let _ = event_tx.send(Notification {
                                    subscription_type: sub_type,
                                    event: e.clone(),
                                    message_ts,
                                });
                            }
                        }
                        "session_close" => {
                            tracing::info!("EventSub session closed by Twitch");
                            break;
                        }
                        _ => {}
                    }
                }
                connected.store(false, Ordering::SeqCst);
                disconnected.notify_waiters();
            });
        }

        let mut this = Self {
            session_id: String::new(),
            event_rx,
            connected,
            disconnected,
        };

        let deadline = tokio::time::Instant::now() + WELCOME_TIMEOUT;
        loop {
            if let Some(sid) = session_id.lock().unwrap().clone() {
                this.session_id = sid;
                break;
            }
            if tokio::time::Instant::now() >= deadline {
                return Err("timeout waiting for session_welcome".into());
            }
            tokio::select! {
                _ = welcome.notified() => {}
                _ = tokio::time::sleep(Duration::from_millis(50)) => {}
            }
        }

        tracing::info!("EventSub session started (session_id={})", this.session_id);
        Ok(this)
    }

    /// The session ID, used to bind REST subscriptions to this connection.
    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    /// Receives the next notification, or `None` when the connection dropped.
    pub async fn recv(&mut self) -> Option<Notification> {
        self.event_rx.recv().await
    }

    pub fn is_connected(&self) -> bool {
        self.connected.load(Ordering::SeqCst)
    }

    /// Waits until the connection drops.
    pub async fn wait_disconnected(&self) {
        self.disconnected.notified().await;
    }
}

// ---------------------------------------------------------------------------
// test helpers
// ---------------------------------------------------------------------------

/// Synthetic event for the `/test/<kind>` debug endpoint (argus test button).
pub fn fake_event(kind: &str) -> Option<AlertEvent> {
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    Some(match kind {
        "follow" => AlertEvent::Follow {
            user: "test_fan".into(),
            display_name: "TestFan".into(),
            ts,
        },
        "sub" => AlertEvent::Sub {
            user: "test_fan".into(),
            display_name: "TestFan".into(),
            tier: 1000,
            is_gift: false,
            ts,
        },
        "raid" => AlertEvent::Raid {
            from_user: "test_raider".into(),
            display_name: "TestRaider".into(),
            viewers: 42,
            ts,
        },
        "cheer" => AlertEvent::Cheer {
            user: "test_cheerer".into(),
            display_name: "TestCheerer".into(),
            bits: 500,
            is_anonymous: false,
            message: "keryx!".into(),
            ts,
        },
        "redeem" => AlertEvent::Redeem {
            user: "test_redeemer".into(),
            display_name: "TestRedeemer".into(),
            reward: "Test reward".into(),
            prompt: String::new(),
            ts,
        },
        "ban" => AlertEvent::Ban {
            user: "test_troll".into(),
            display_name: "TestTroll".into(),
            moderator: "mod".into(),
            reason: "test alert".into(),
            is_permanent: false,
            ends_at: None,
            ts,
        },
        "unban" => AlertEvent::Unban {
            user: "test_troll".into(),
            display_name: "TestTroll".into(),
            moderator: "mod".into(),
            ts,
        },
        "prediction" => AlertEvent::Prediction {
            phase: "locked".into(),
            title: "Will this work?".into(),
            winning_outcome_id: None,
            outcomes: vec![
                Outcome {
                    id: "1".into(),
                    title: "Yes".into(),
                    color: "BLUE".into(),
                    users: 10,
                    channel_points: 100,
                },
                Outcome {
                    id: "2".into(),
                    title: "No".into(),
                    color: "PINK".into(),
                    users: 2,
                    channel_points: 50,
                },
            ],
            ts,
        },
        _ => return None,
    })
}

/// Fills {user}/{count}/{title}/{message}/{reward} placeholders in a text template.
pub fn render_text(template: &str, ev: &AlertEvent) -> String {
    let (user, count, title, message, reward): (
        &str,
        Option<u64>,
        Option<&str>,
        Option<&str>,
        Option<&str>,
    ) = match ev {
        AlertEvent::Follow { display_name, .. } => (display_name, None, None, None, None),
        AlertEvent::Sub { display_name, .. } => (display_name, None, None, None, None),
        AlertEvent::Raid {
            display_name,
            viewers,
            ..
        } => (display_name, Some(*viewers), None, None, None),
        AlertEvent::Cheer {
            display_name, bits, ..
        } => (display_name, Some(*bits), None, None, None),
        AlertEvent::Trigger {
            display_name,
            message,
            ..
        } => (display_name, None, None, Some(message.as_str()), None),
        AlertEvent::Redeem {
            display_name,
            reward,
            ..
        } => (display_name, None, None, None, Some(reward.as_str())),
        AlertEvent::Ban { display_name, .. } => (display_name, None, None, None, None),
        AlertEvent::Unban { display_name, .. } => (display_name, None, None, None, None),
        AlertEvent::Prediction { title, .. } => ("", None, Some(title.as_str()), None, None),
        AlertEvent::Chat { .. } => ("", None, None, None, None),
    };

    template
        .replace("{user}", user)
        .replace("{count}", &count.map(|c| c.to_string()).unwrap_or_default())
        .replace("{title}", title.unwrap_or_default())
        .replace("{message}", message.unwrap_or_default())
        .replace("{reward}", reward.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_follow() {
        let e = serde_json::json!({
            "user_id": "u1", "user_login": "viewer", "user_name": "Viewer",
            "moderator_user_id": "b1", "moderator_login": "chan",
            "followed_at": "2026-12-12T10:00:00Z"
        });
        match parse_notification("channel.follow", &e, None) {
            Some(AlertEvent::Follow {
                user,
                display_name,
                ts,
            }) => {
                assert_eq!(user, "viewer");
                assert_eq!(display_name, "Viewer");
                assert!(ts > 0);
            }
            other => panic!("expected Follow, got {other:?}"),
        }
    }

    #[test]
    fn parses_sub_string_tier() {
        let e = serde_json::json!({
            "user": {"login": "subber", "display_name": "Subber"},
            "subscription": {"tier": "2000", "is_gift": true}
        });
        match parse_notification("channel.subscribe", &e, None) {
            Some(AlertEvent::Sub { tier, is_gift, .. }) => {
                assert_eq!(tier, 2000);
                assert!(is_gift);
            }
            other => panic!("expected Sub, got {other:?}"),
        }
    }

    #[test]
    fn parses_prime_as_1000() {
        let e = serde_json::json!({
            "user": {"login": "p", "display_name": "P"},
            "subscription": {"tier": "prime"}
        });
        match parse_notification("channel.subscribe", &e, None) {
            Some(AlertEvent::Sub { tier, .. }) => assert_eq!(tier, 1000),
            other => panic!("expected Sub, got {other:?}"),
        }
    }

    #[test]
    fn parses_cheer_anonymous() {
        let e = serde_json::json!({"is_anonymous": true, "bits": 500, "message": "gl hf"});
        match parse_notification("channel.cheer", &e, None) {
            Some(AlertEvent::Cheer {
                user,
                display_name,
                bits,
                is_anonymous,
                message,
                ..
            }) => {
                assert!(is_anonymous);
                assert_eq!(user, "anonymous");
                assert_eq!(display_name, "Anonymous");
                assert_eq!(bits, 500);
                assert_eq!(message, "gl hf");
            }
            other => panic!("expected Cheer, got {other:?}"),
        }
    }

    #[test]
    fn parses_ban_timeout() {
        let e = serde_json::json!({
            "user_id": "u1", "user_login": "troller", "user_name": "Troller",
            "moderator_login": "mod1", "reason": "spam",
            "banned_at": "2026-12-12T10:00:00Z",
            "ends_at": "2026-12-12T10:10:00Z", "is_permanent": false
        });
        match parse_notification("channel.ban", &e, None) {
            Some(AlertEvent::Ban {
                user,
                moderator,
                reason,
                is_permanent,
                ends_at,
                ..
            }) => {
                assert_eq!(user, "troller");
                assert_eq!(moderator, "mod1");
                assert_eq!(reason, "spam");
                assert!(!is_permanent);
                assert_eq!(ends_at.as_deref(), Some("2026-12-12T10:10:00Z"));
            }
            other => panic!("expected Ban, got {other:?}"),
        }
    }

    #[test]
    fn parses_prediction_end() {
        let e = serde_json::json!({
            "id": "p1", "title": "Will we win?",
            "winning_outcome_id": "o2",
            "outcomes": [
                {"id": "o1", "title": "Yes", "color": "blue", "users": 10, "channel_points": 100},
                {"id": "o2", "title": "No", "color": "pink", "users": 5, "channel_points": 50}
            ]
        });
        match parse_notification("channel.prediction.end", &e, None) {
            Some(AlertEvent::Prediction {
                phase,
                title,
                winning_outcome_id,
                outcomes,
                ..
            }) => {
                assert_eq!(phase, "end");
                assert_eq!(title, "Will we win?");
                assert_eq!(winning_outcome_id.as_deref(), Some("o2"));
                assert_eq!(outcomes.len(), 2);
                assert_eq!(outcomes[1].title, "No");
            }
            other => panic!("expected Prediction, got {other:?}"),
        }
    }

    #[test]
    fn parses_chat_message() {
        let e = serde_json::json!({
            "chatter_user_id": "u2", "chatter_user_login": "chatter",
            "message": {"text": "pogchamp"}
        });
        match parse_notification("channel.chat.message", &e, None) {
            Some(AlertEvent::Chat { user, message, .. }) => {
                assert_eq!(user, "chatter");
                assert_eq!(message, "pogchamp");
            }
            other => panic!("expected Chat, got {other:?}"),
        }
    }

    #[test]
    fn unknown_type_is_none() {
        assert!(
            parse_notification("channel.hype_train.begin", &serde_json::json!({}), None).is_none()
        );
    }

    #[test]
    fn message_ts_fallback() {
        let e = serde_json::json!({
            "user_id": "u1", "user_login": "v", "user_name": "V",
            "moderator_user_id": "b1", "moderator_login": "c"
        });
        match parse_notification("channel.follow", &e, Some("2026-12-12T10:00:00Z")) {
            Some(AlertEvent::Follow { ts, .. }) => {
                assert_eq!(
                    ts,
                    chrono::DateTime::parse_from_rfc3339("2026-12-12T10:00:00Z")
                        .unwrap()
                        .timestamp()
                );
            }
            other => panic!("expected Follow, got {other:?}"),
        }
    }
}
