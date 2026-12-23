//! The EventSub subscription ids this process created, keyed by event type.
//!
//! Twitch allows three subscriptions per type and condition, and every
//! websocket subscription holds a slot in a transport budget shared by the
//! whole client id. Every bot here shares one client id, so a subscription a
//! process leaves behind keeps occupying a slot until something deletes it.
//! Listing the subscriptions and deleting the ones that look abandoned is not
//! an option: it cuts the live feed of every other bot listening to the same
//! channel.
//!
//! So the rule is narrow: **only ids recorded here are ever deleted.** The
//! record survives a crash or a `kill -9`, which is the whole point.
//!
//! Keyed by event type rather than a plain list, because keryx subscribes to
//! ten types on one connection: a reconnect must free the previous id of that
//! type and keep the other nine.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_json::{json, Value};

#[derive(Default)]
pub struct OwnSubscriptions {
    path: PathBuf,
    by_event: BTreeMap<String, String>,
}

impl OwnSubscriptions {
    /// Reads the store. A missing or corrupted file means "no ids": the worst
    /// case is a slot left occupied until the next restart.
    pub fn load(path: PathBuf) -> Self {
        let by_event = std::fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
            .and_then(|v| {
                Some(
                    v.get("subscriptions")?
                        .as_object()?
                        .iter()
                        .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                        .collect::<BTreeMap<_, _>>(),
                )
            })
            .unwrap_or_default();
        Self { path, by_event }
    }

    /// Records `id` as ours for `event` and returns the id it replaced, which
    /// the caller must delete. A reconnect mints a new id: keeping the old one
    /// spends a slot on every session.
    pub fn put(&mut self, event: &str, id: String) -> Option<String> {
        let replaced = self.by_event.insert(event.to_string(), id);
        self.save();
        replaced
    }

    /// Returns every recorded id and empties the store. Used at startup, to
    /// free what a previous run left behind.
    pub fn take(&mut self) -> Vec<String> {
        let ids = self.by_event.values().cloned().collect();
        self.by_event.clear();
        self.save();
        ids
    }

    fn save(&self) {
        if let Some(parent) = self.path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let body = json!({
            "subscriptions": self.by_event,
        });
        let Ok(text) = serde_json::to_string_pretty(&body) else {
            return;
        };
        let _ = std::fs::write(&self.path, text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store(name: &str) -> OwnSubscriptions {
        let path = std::env::temp_dir().join(format!("keryx-own-subs-{name}.json"));
        let _ = std::fs::remove_file(&path);
        OwnSubscriptions::load(path)
    }

    #[test]
    fn put_keeps_one_id_per_event_and_returns_the_replaced_one() {
        let mut store = temp_store("put");
        assert_eq!(store.put("channel.follow", "f1".into()), None);
        store.put("channel.raid", "r1".into());

        // Same event again: the old id comes back so the caller can free it.
        assert_eq!(
            store.put("channel.follow", "f2".into()),
            Some("f1".to_string())
        );

        let reloaded = OwnSubscriptions::load(store.path.clone());
        assert_eq!(reloaded.by_event.len(), 2);
        assert_eq!(reloaded.by_event["channel.follow"], "f2");
        assert_eq!(reloaded.by_event["channel.raid"], "r1");
        let _ = std::fs::remove_file(store.path);
    }

    #[test]
    fn take_returns_every_event_and_empties_the_store() {
        let mut store = temp_store("take");
        store.put("channel.follow", "f1".into());
        store.put("channel.raid", "r1".into());

        let mut ids = store.take();
        ids.sort();
        assert_eq!(ids, vec!["f1".to_string(), "r1".to_string()]);
        assert!(OwnSubscriptions::load(store.path.clone())
            .by_event
            .is_empty());
        let _ = std::fs::remove_file(store.path);
    }

    #[test]
    fn a_corrupt_file_reads_as_no_ids() {
        let path = std::env::temp_dir().join("keryx-own-subs-corrupt.json");
        let _ = std::fs::write(&path, "not json");
        assert!(OwnSubscriptions::load(path.clone()).by_event.is_empty());
        let _ = std::fs::remove_file(path);
    }
}
