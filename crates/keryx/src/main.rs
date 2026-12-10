//! Keryx — Twitch alerts bot binary.
//!
//! Wires: auth (shared twitch-auth, DCF on first run) → Helix (broadcaster id,
//! EventSub subscriptions) → overlay HTTP/WS server → EventSub event loop with
//! reconnect. Alert payloads follow the CONTRACT.md WS schema.

use std::sync::Arc;

use keryx_core::{auth, config, eventsub, helix, overlay, paths};

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt().init();
    tracing::info!("keryx v{}", env!("CARGO_PKG_VERSION"));

    let paths = paths::KeryxPaths::init();
    let cfg = config::KeryxConfig::load(&paths.config_file());
    seed_readmes(&paths);
    keryx_core::assets::seed_sounds(&paths.sounds_dir());

    let client_id = match auth::client_id() {
        Ok(id) => id,
        Err(e) => {
            eprintln!("keryx: cannot read twitch-auth client id: {e}");
            std::process::exit(1);
        }
    };
    let hx = helix::Helix::new(client_id);

    // Resolve the broadcaster (also bootstraps the token / DCF on first run).
    let me = match hx.get_me().await {
        Ok(me) => me,
        Err(e) => {
            eprintln!("keryx: cannot resolve broadcaster account: {e}");
            std::process::exit(1);
        }
    };
    tracing::info!("broadcaster: {} ({})", me.login, me.id);

    // Overlay server.
    let manager = Arc::new(overlay::WsManager::new());
    let app = overlay::router(
        manager.clone(),
        paths.sounds_dir(),
        paths.media_dir(),
        cfg.position.clone(),
    );
    let listener = match tokio::net::TcpListener::bind(("0.0.0.0", cfg.port)).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("keryx: cannot bind port {}: {e}", cfg.port);
            std::process::exit(1);
        }
    };
    tracing::info!("overlay server on port {}", cfg.port);
    tokio::spawn(async move {
        if let Err(e) = axum::serve(listener, app).await {
            tracing::error!("overlay server error: {e}");
        }
    });

    // EventSub loop with reconnect + backoff.
    let mut backoff = 2u64;
    loop {
        let mut conn = match eventsub::EventSub::connect().await {
            Ok(c) => c,
            Err(e) => {
                tracing::error!("EventSub connect failed: {e}");
                tokio::time::sleep(std::time::Duration::from_secs(backoff)).await;
                backoff = (backoff * 2).min(60);
                continue;
            }
        };
        backoff = 2;
        subscribe_all(&hx, &conn, &cfg, &me.id).await;

        loop {
            tokio::select! {
                _ = shutdown() => {
                    tracing::info!("shutdown signal received");
                    return;
                }
                n = conn.recv() => {
                    let Some(n) = n else { break };
                    handle_notification(&n, &cfg, &manager).await;
                }
            }
        }
        tracing::warn!("EventSub disconnected, reconnecting");
    }
}

async fn shutdown() {
    let _ = tokio::signal::ctrl_c().await;
}

/// Subscribes to every enabled event type, bound to the current session.
async fn subscribe_all(hx: &helix::Helix, conn: &eventsub::EventSub, cfg: &config::KeryxConfig, broadcaster_id: &str) {
    let b = serde_json::json!(broadcaster_id);
    let subs: Vec<(&str, &str, serde_json::Value, bool)> = vec![
        (
            "channel.follow",
            "2",
            serde_json::json!({ "broadcaster_user_id": b, "moderator_user_id": b }),
            cfg.alerts.follow,
        ),
        (
            "channel.subscribe",
            "1",
            serde_json::json!({ "broadcaster_user_id": b }),
            cfg.alerts.subscribe,
        ),
        (
            "channel.raid",
            "1",
            serde_json::json!({ "to_broadcaster_user_id": b }),
            cfg.alerts.raid,
        ),
        (
            "channel.cheer",
            "1",
            serde_json::json!({ "broadcaster_user_id": b }),
            cfg.alerts.cheer,
        ),
        (
            "channel.chat.message",
            "1",
            serde_json::json!({ "broadcaster_user_id": b, "user_id": b }),
            !cfg.triggers.is_empty(),
        ),
        (
            "channel.channel_points_custom_reward_redemption.add",
            "1",
            serde_json::json!({ "broadcaster_user_id": b }),
            cfg.alerts.redemptions,
        ),
        (
            "channel.ban",
            "1",
            serde_json::json!({ "broadcaster_user_id": b }),
            cfg.alerts.moderation,
        ),
        (
            "channel.unban",
            "1",
            serde_json::json!({ "broadcaster_user_id": b }),
            cfg.alerts.moderation,
        ),
        (
            "channel.prediction.begin",
            "1",
            serde_json::json!({ "broadcaster_user_id": b }),
            cfg.alerts.predictions,
        ),
        (
            "channel.prediction.lock",
            "1",
            serde_json::json!({ "broadcaster_user_id": b }),
            cfg.alerts.predictions,
        ),
        (
            "channel.prediction.end",
            "1",
            serde_json::json!({ "broadcaster_user_id": b }),
            cfg.alerts.predictions,
        ),
    ];

    for (event_type, version, condition, enabled) in subs {
        if !enabled {
            continue;
        }
        match hx
            .create_eventsub_websocket_subscription(event_type, version, &condition, conn.session_id())
            .await
        {
            Ok(id) => tracing::info!("subscribed {event_type} (sub_id={id})"),
            Err(e) => tracing::error!("failed to subscribe {event_type}: {e}"),
        }
    }
}

/// Parses a notification, applies config (toggles, sounds, texts, media,
/// triggers) and broadcasts the contract WS payload.
async fn handle_notification(
    n: &eventsub::Notification,
    cfg: &config::KeryxConfig,
    manager: &Arc<overlay::WsManager>,
) {
    let Some(ev) = eventsub::parse_notification(
        &n.subscription_type,
        &n.event,
        n.message_ts.as_deref(),
    ) else {
        return;
    };

    // Chat messages: emit only when they match a configured trigger.
    let ev = match &ev {
        eventsub::AlertEvent::Chat {
            user,
            display_name,
            message,
            ts,
        } => {
            let Some(trig) = cfg.triggers.iter().find(|t| t.matches(message)) else {
                return;
            };
            (
                eventsub::AlertEvent::Trigger {
                    user: user.clone(),
                    display_name: display_name.clone(),
                    keyword: trig.keyword.clone(),
                    message: message.clone(),
                    ts: *ts,
                },
                trig.sound.clone(),
                "trigger".to_string(),
            )
        }
        other => {
            let (key, enabled) = match other {
                eventsub::AlertEvent::Follow { .. } => ("follow", cfg.alerts.follow),
                eventsub::AlertEvent::Sub { .. } => ("sub", cfg.alerts.subscribe),
                eventsub::AlertEvent::Raid { .. } => ("raid", cfg.alerts.raid),
                eventsub::AlertEvent::Cheer { .. } => ("cheer", cfg.alerts.cheer),
                eventsub::AlertEvent::Redeem { .. } => ("redeem", cfg.alerts.redemptions),
                eventsub::AlertEvent::Ban { .. } => ("ban", cfg.alerts.moderation),
                eventsub::AlertEvent::Unban { .. } => ("unban", cfg.alerts.moderation),
                eventsub::AlertEvent::Prediction { .. } => ("prediction", cfg.alerts.predictions),
                _ => return,
            };
            if !enabled {
                return;
            }
            (other.clone(), String::new(), key.to_string())
        }
    };

    let (ev, sound_override, key) = ev;

    // Sound: trigger override, else per-tier sub, else generic.
    let tier = match &ev {
        eventsub::AlertEvent::Sub { tier, .. } => Some(*tier),
        _ => None,
    };
    let sound = if sound_override.is_empty() {
        cfg.sound_for(&key, tier)
    } else {
        Some(sound_override)
    };

    let mut payload = match serde_json::to_value(&ev) {
        Ok(v) => v,
        Err(e) => {
            tracing::error!("cannot serialize event: {e}");
            return;
        }
    };
    if let Some(sound) = sound {
        payload["sound"] = serde_json::json!(sound);
    }
    payload["text"] = serde_json::json!(render_text(
        cfg.text_for(&key),
        &ev,
    ));
    if let Some(media) = cfg.media_for(&key) {
        payload["media"] = serde_json::json!(media);
    }

    manager.broadcast(&payload).await;
}

/// Fills {user}/{count}/{title}/{message} placeholders in a text template.
fn render_text(template: &str, ev: &eventsub::AlertEvent) -> String {
    let (user, count, title, message, reward): (&str, Option<u64>, Option<&str>, Option<&str>, Option<&str>) = match ev {
        eventsub::AlertEvent::Follow { display_name, .. } => (display_name, None, None, None, None),
        eventsub::AlertEvent::Sub { display_name, .. } => (display_name, None, None, None, None),
        eventsub::AlertEvent::Raid { display_name, viewers, .. } => (
            display_name,
            Some(*viewers),
            None,
            None,
            None,
        ),
        eventsub::AlertEvent::Cheer { display_name, bits, .. } => (
            display_name,
            Some(*bits),
            None,
            None,
            None,
        ),
        eventsub::AlertEvent::Trigger { display_name, message, .. } => (
            display_name,
            None,
            None,
            Some(message.as_str()),
            None,
        ),
        eventsub::AlertEvent::Redeem { display_name, reward, .. } => (
            display_name,
            None,
            None,
            None,
            Some(reward.as_str()),
        ),
        eventsub::AlertEvent::Ban { display_name, .. } => (display_name, None, None, None, None),
        eventsub::AlertEvent::Unban { display_name, .. } => (display_name, None, None, None, None),
        eventsub::AlertEvent::Prediction { title, .. } => ("", None, Some(title.as_str()), None, None),
        eventsub::AlertEvent::Chat { .. } => ("", None, None, None, None),
    };

    template
        .replace("{user}", user)
        .replace("{count}", &count.map(|c| c.to_string()).unwrap_or_default())
        .replace("{title}", title.unwrap_or_default())
        .replace("{message}", message.unwrap_or_default())
        .replace("{reward}", reward.unwrap_or_default())
}

/// Writes a README into sounds/ and media/ dirs on first run.
fn seed_readmes(paths: &paths::KeryxPaths) {
    let sounds_readme = paths.sounds_dir().join("README.txt");
    if !sounds_readme.exists() {
        std::fs::write(
            &sounds_readme,
            "Drop sound files here (mp3/ogg/wav). Names must match the `sounds:` block in ~/.config/keryx/config.yaml.\n",
        )
        .ok();
    }
    let media_readme = paths.media_dir().join("README.txt");
    if !media_readme.exists() {
        std::fs::write(
            &media_readme,
            "Drop custom animation files here (png/gif/webm/mp4). Map them in the `media:` block of ~/.config/keryx/config.yaml to override the built-in SVG animations per event type.\n",
        )
        .ok();
    }
}