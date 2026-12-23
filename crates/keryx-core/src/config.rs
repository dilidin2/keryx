//! Keryx config: YAML file at `~/.config/keryx/config.yaml`, defaults in code.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct KeryxConfig {
    pub port: u16,
    pub position: String,
    /// Event type -> sound file name inside the sounds dir.
    pub sounds: BTreeMap<String, String>,
    pub alerts: AlertsConfig,
    /// Event type -> custom media file name inside the media dir (empty = SVG default).
    pub media: BTreeMap<String, String>,
    pub triggers: Vec<Trigger>,
    /// Event type -> text template with {user}/{count}/{title}/{message} placeholders.
    pub texts: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AlertsConfig {
    pub follow: bool,
    pub subscribe: bool,
    pub raid: bool,
    pub cheer: bool,
    pub moderation: bool,
    pub predictions: bool,
    /// Default OFF: visema/phonema already react to redemptions.
    pub redemptions: bool,
}

impl Default for AlertsConfig {
    fn default() -> Self {
        Self {
            follow: true,
            subscribe: true,
            raid: true,
            cheer: true,
            moderation: true,
            predictions: true,
            redemptions: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Trigger {
    pub keyword: String,
    pub sound: String,
}

impl Trigger {
    /// Case-insensitive whole-word/phrase match: "pog" fires on "pog!" but
    /// not on "pogchamp".
    pub fn matches(&self, message: &str) -> bool {
        contains_whole_word(&message.to_lowercase(), &self.keyword.to_lowercase())
    }
}

/// True if `kw` appears in `msg` (both lowercased) with word boundaries.
fn contains_whole_word(msg: &str, kw: &str) -> bool {
    if kw.is_empty() {
        return false;
    }
    let m: Vec<char> = msg.chars().collect();
    let k: Vec<char> = kw.chars().collect();
    let mut start = 0;
    while start + k.len() <= m.len() {
        if m[start..start + k.len()] == k[..] {
            let before_ok = start == 0 || !m[start - 1].is_alphanumeric();
            let after_idx = start + k.len();
            let after_ok = after_idx == m.len() || !m[after_idx].is_alphanumeric();
            if before_ok && after_ok {
                return true;
            }
        }
        start += 1;
    }
    false
}

impl Default for KeryxConfig {
    fn default() -> Self {
        let mut sounds = BTreeMap::new();
        sounds.insert("follow".into(), "follow.wav".into());
        sounds.insert("sub".into(), "sub.wav".into());
        sounds.insert("raid".into(), "raid.wav".into());
        sounds.insert("cheer".into(), "cheer.wav".into());
        sounds.insert("ban".into(), "ban.wav".into());
        sounds.insert("unban".into(), "unban.wav".into());
        sounds.insert("prediction".into(), "prediction.wav".into());
        sounds.insert("trigger".into(), "trigger.wav".into());

        let mut texts = BTreeMap::new();
        texts.insert("follow".into(), "{user} just followed!".into());
        texts.insert("sub".into(), "{user} just subscribed!".into());
        texts.insert(
            "raid".into(),
            "{user} is raiding with {count} viewers!".into(),
        );
        texts.insert("cheer".into(), "{user} just cheered {count} bits!".into());
        texts.insert("ban".into(), "{user} has been banned!".into());
        texts.insert("unban".into(), "{user} has been unbanned!".into());
        texts.insert("prediction".into(), "Prediction: {title}".into());
        texts.insert("trigger".into(), "{user}: {message}".into());
        texts.insert("redeem".into(), "{user} redeemed: {reward}".into());

        Self {
            port: 3210,
            position: "bottom-right".into(),
            sounds,
            alerts: AlertsConfig::default(),
            media: BTreeMap::new(),
            triggers: vec![],
            texts,
        }
    }
}

impl KeryxConfig {
    /// Loads config.yaml from `path`; missing file or parse error falls back
    /// to defaults (bot must always start).
    pub fn load(path: &Path) -> Self {
        if path.exists() {
            if let Ok(raw) = std::fs::read_to_string(path) {
                if let Ok(cfg) = serde_yaml::from_str::<KeryxConfig>(&raw) {
                    return cfg;
                }
            }
            tracing::warn!("config.yaml unparseable, using defaults");
            return Self::default();
        }
        // First run: seed the default config so it exists and is editable.
        let cfg = Self::default();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(yaml) = serde_yaml::to_string(&cfg) {
            match std::fs::write(path, yaml) {
                Ok(()) => tracing::info!("seeded default config.yaml"),
                Err(e) => tracing::warn!("cannot seed config.yaml: {e}"),
            }
        }
        cfg
    }

    /// Sound file for an event. Sub alerts pick the per-tier key when present
    /// (`sub_2000`), else the generic `sub`.
    pub fn sound_for(&self, event: &str, tier: Option<u32>) -> Option<String> {
        if let Some(t) = tier {
            let key = format!("sub_{t}");
            if let Some(f) = self.sounds.get(&key) {
                if !f.is_empty() {
                    return Some(f.clone());
                }
            }
        }
        self.sounds.get(event).filter(|f| !f.is_empty()).cloned()
    }

    /// Custom media file for an event, if configured.
    pub fn media_for(&self, event: &str) -> Option<&str> {
        self.media
            .get(event)
            .map(|s| s.as_str())
            .filter(|s| !s.is_empty())
    }

    /// Text template for an event.
    pub fn text_for(&self, event: &str) -> &str {
        self.texts
            .get(event)
            .map(|s| s.as_str())
            .unwrap_or("{user}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_parse() {
        let c = KeryxConfig::default();
        assert_eq!(c.port, 3210);
        assert!(c.alerts.follow && !c.alerts.redemptions);
        assert_eq!(c.sound_for("sub", Some(2000)).as_deref(), Some("sub.wav"));
        assert_eq!(c.sound_for("follow", None).as_deref(), Some("follow.wav"));
        assert_eq!(c.text_for("follow"), "{user} just followed!");
        assert_eq!(c.text_for("unknown"), "{user}");
        assert!(c.media_for("follow").is_none());
    }

    #[test]
    fn yaml_roundtrip() {
        let c = KeryxConfig::default();
        let y = serde_yaml::to_string(&c).unwrap();
        let back: KeryxConfig = serde_yaml::from_str(&y).unwrap();
        assert_eq!(back.port, c.port);
        assert_eq!(back.sounds.len(), c.sounds.len());
    }

    #[test]
    fn partial_yaml_fills_defaults() {
        let y = "port: 4000\nalerts:\n  follow: false\n";
        let c: KeryxConfig = serde_yaml::from_str(y).unwrap();
        assert_eq!(c.port, 4000);
        assert!(!c.alerts.follow);
        assert!(c.alerts.raid);
        assert_eq!(
            c.text_for("raid"),
            "{user} is raiding with {count} viewers!"
        );
    }

    #[test]
    fn trigger_matches_case_insensitive() {
        let t = Trigger {
            keyword: "pogchamp".into(),
            sound: "pog.wav".into(),
        };
        assert!(t.matches("POGCHAMP!"));
        assert!(t.matches("big pogchamp moment"));
        assert!(!t.matches("pog"));
    }

    #[test]
    fn trigger_word_boundary() {
        let t = Trigger {
            keyword: "pog".into(),
            sound: "pog.wav".into(),
        };
        assert!(t.matches("pog!"));
        assert!(t.matches("POG"));
        assert!(t.matches("hey pog there"));
        assert!(!t.matches("pogchamp"));
        assert!(!t.matches("epog"));
    }
}
