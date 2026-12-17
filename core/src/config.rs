//! User configuration persisted as TOML at ~/.config/simdrive/config.toml
//! (XDG_CONFIG_HOME honoured). All fields optional with sane defaults.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub last_device: Option<String>,
    #[serde(default = "default_width")]
    pub stream_width: u32,
    #[serde(default = "default_fps")]
    pub stream_fps: u32,
    /// "dark" | "light" | "system"
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default)]
    pub screenshot_dir: Option<String>,
    /// Attach to a remote serve endpoint (host:port) instead of local status.
    #[serde(default)]
    pub serve_host: Option<String>,
    #[serde(default)]
    pub serve_token: Option<String>,
    #[serde(default)]
    pub attach_on_start: bool,
    /// Disable UI animations/transitions (also honoured via
    /// prefers-reduced-motion at the CSS level).
    #[serde(default)]
    pub reduce_motion: bool,
    /// Path to a custom app icon (square PNG, 64-4096 px). None = built-in icon.
    #[serde(default)]
    pub icon: Option<String>,
}

fn default_width() -> u32 {
    900
}
fn default_fps() -> u32 {
    20
}
fn default_theme() -> String {
    "dark".to_string()
}

impl Default for Config {
    fn default() -> Self {
        Self {
            last_device: None,
            stream_width: default_width(),
            stream_fps: default_fps(),
            theme: default_theme(),
            screenshot_dir: None,
            serve_host: None,
            serve_token: None,
            attach_on_start: false,
            reduce_motion: false,
            icon: None,
        }
    }
}

pub fn config_path() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("simdrive").join("config.toml");
        }
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".config/simdrive/config.toml")
}

pub fn load() -> Config {
    match std::fs::read(config_path()) {
        Ok(bytes) => toml::from_str(&String::from_utf8_lossy(&bytes)).unwrap_or_default(),
        Err(_) => Config::default(),
    }
}

pub fn save(cfg: &Config) -> std::io::Result<PathBuf> {
    let path = config_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let text = toml::to_string_pretty(cfg)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    let tmp = path.with_extension("toml.tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, &path)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults() {
        let c = Config::default();
        assert_eq!(c.stream_width, 900);
        assert_eq!(c.stream_fps, 20);
        assert_eq!(c.theme, "dark");
        assert!(c.icon.is_none());
    }

    #[test]
    fn toml_roundtrip() {
        let c = Config {
            last_device: Some("iphone18pro".into()),
            stream_width: 540,
            ..Config::default()
        };
        let text = toml::to_string_pretty(&c).unwrap();
        let back: Config = toml::from_str(&text).unwrap();
        assert_eq!(back.last_device.as_deref(), Some("iphone18pro"));
        assert_eq!(back.stream_width, 540);
    }
}
