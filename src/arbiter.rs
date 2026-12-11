//! Co-drive arbiter: who is allowed to drive the device right now.
//!
//! The UI is the enforcer for everything *it* sends. External agents obey
//! the same gate by running 'simdrive check' before each action (exit 0 =
//! agent may drive, 10 = a human has taken over). State lives in a small
//! JSON file so the GUI, the CLI gate, and any agent can share it.

use serde::{Deserialize, Serialize};
use std::io;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Agent,
    Human,
}

#[allow(dead_code)]
impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Agent => "agent",
            Mode::Human => "human",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriveState {
    pub mode: Mode,
    #[serde(default)]
    pub device: Option<String>,
    #[serde(default)]
    pub updated_unix: u64,
}

impl Default for DriveState {
    fn default() -> Self {
        Self {
            mode: Mode::Agent,
            device: None,
            updated_unix: now_unix(),
        }
    }
}

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// State file: XDG_DATA_HOME/simdrive/state.json or ~/.local/share/simdrive/state.json
pub fn state_path() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("simdrive").join("state.json");
        }
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".local/share/simdrive/state.json")
}

pub fn load() -> DriveState {
    match std::fs::read(state_path()) {
        Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
        Err(_) => DriveState::default(),
    }
}

pub fn save(mode: Mode, device: Option<&str>) -> io::Result<PathBuf> {
    let state = DriveState {
        mode,
        device: device.map(str::to_string),
        updated_unix: now_unix(),
    };
    let path = state_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(&state)?)?;
    std::fs::rename(&tmp, &path)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_is_agent() {
        assert_eq!(DriveState::default().mode, Mode::Agent);
    }
    #[test]
    fn mode_roundtrip() {
        let s = DriveState {
            mode: Mode::Human,
            device: Some("iphone18pro".into()),
            updated_unix: 1,
        };
        let v = serde_json::to_value(&s).unwrap();
        assert_eq!(v["mode"], "human");
        let back: DriveState = serde_json::from_value(v).unwrap();
        assert_eq!(back.mode, Mode::Human);
        assert_eq!(back.device.as_deref(), Some("iphone18pro"));
    }
}
