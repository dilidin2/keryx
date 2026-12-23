//! XDG base-directory layout for the standalone executable.
//!
//! - `~/.config/keryx/` — `config.yaml`
//! - `~/.local/share/keryx/` — `sounds/`, `media/`
//! - `~/.local/state/keryx/` — logs and runtime state
//!
//! Honors the standard `$XDG_CONFIG_HOME` and `$XDG_DATA_HOME` overrides.

use std::path::PathBuf;

/// The resolved directory layout for the app.
pub struct KeryxPaths {
    /// `~/.config/keryx` — config files.
    pub config_dir: PathBuf,
    /// `~/.local/share/keryx` — user data (sounds, media).
    pub data_dir: PathBuf,
    /// `~/.local/state/keryx` — logs and runtime state.
    pub state_dir: PathBuf,
}

impl KeryxPaths {
    /// Resolves the standard directories (honoring XDG overrides) and creates
    /// them if missing.
    pub fn init() -> Self {
        let home = std::env::var("HOME").expect("HOME environment variable not set");
        let xdg_config = std::env::var("XDG_CONFIG_HOME")
            .ok()
            .filter(|p| !p.is_empty());
        let xdg_data = std::env::var("XDG_DATA_HOME")
            .ok()
            .filter(|p| !p.is_empty());
        let xdg_state = std::env::var("XDG_STATE_HOME")
            .ok()
            .filter(|p| !p.is_empty());
        Self::resolve(
            &home,
            xdg_config.as_deref(),
            xdg_data.as_deref(),
            xdg_state.as_deref(),
        )
    }

    /// Pure resolution logic, separated from env reading for testability.
    fn resolve(
        home: &str,
        xdg_config: Option<&str>,
        xdg_data: Option<&str>,
        xdg_state: Option<&str>,
    ) -> Self {
        let config_dir = xdg_config
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(home).join(".config"))
            .join("keryx");
        let data_dir = xdg_data
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(home).join(".local/share"))
            .join("keryx");
        let state_dir = xdg_state
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(home).join(".local/state"))
            .join("keryx");

        for dir in [
            config_dir.clone(),
            data_dir.join("sounds"),
            data_dir.join("media"),
            state_dir.clone(),
        ] {
            std::fs::create_dir_all(&dir).ok();
        }

        Self {
            config_dir,
            data_dir,
            state_dir,
        }
    }

    /// `~/.config/keryx/config.yaml`
    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.yaml")
    }

    /// `~/.local/share/keryx/sounds`
    pub fn sounds_dir(&self) -> PathBuf {
        self.data_dir.join("sounds")
    }

    /// `~/.local/share/keryx/media`
    pub fn media_dir(&self) -> PathBuf {
        self.data_dir.join("media")
    }

    /// `~/.local/state/keryx/keryx.log`
    pub fn log_file(&self) -> PathBuf {
        self.state_dir.join("keryx.log")
    }

    /// `~/.local/state/keryx/eventsub_own.json` — the subscriptions this
    /// process created, so the next run can free them.
    pub fn eventsub_own(&self) -> PathBuf {
        self.state_dir.join("eventsub_own.json")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_honors_xdg() {
        let p = KeryxPaths::resolve("/home/x", Some("/cfg"), Some("/data"), Some("/state"));
        assert_eq!(p.config_dir, PathBuf::from("/cfg/keryx"));
        assert_eq!(p.data_dir, PathBuf::from("/data/keryx"));
        assert_eq!(p.state_dir, PathBuf::from("/state/keryx"));
    }

    #[test]
    fn resolve_defaults() {
        let p = KeryxPaths::resolve("/home/x", None, None, None);
        assert_eq!(p.config_dir, PathBuf::from("/home/x/.config/keryx"));
        assert_eq!(p.data_dir, PathBuf::from("/home/x/.local/share/keryx"));
        assert_eq!(p.state_dir, PathBuf::from("/home/x/.local/state/keryx"));
    }
}
