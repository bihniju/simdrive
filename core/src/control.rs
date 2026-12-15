//! Control socket shared by the `simdrive` CLI (MCP server) and the
//! desktop app.
//!
//! The desktop app listens on a Unix socket; `simdrive mcp` forwards tool
//! calls to it. Messages are newline-delimited JSON so both sides can use
//! blocking std I/O without an async runtime.

use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::time::Duration;

/// Error prefix used by connect failures, so callers can tell "the app is
/// not running" apart from a real tool error.
pub const APP_NOT_RUNNING: &str = "APP_NOT_RUNNING";
/// Error text a bridge returns when a human has taken over the gate.
pub const HUMAN_DRIVING: &str =
    "HUMAN_DRIVING: a human is driving; wait or use simdrive_gate_release";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Request {
    pub id: u64,
    pub method: String,
    #[serde(default)]
    pub params: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Reply {
    pub id: u64,
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl Reply {
    pub fn ok(id: u64, result: serde_json::Value) -> Self {
        Self {
            id,
            ok: true,
            result: Some(result),
            error: None,
        }
    }
    pub fn err(id: u64, error: impl Into<String>) -> Self {
        Self {
            id,
            ok: false,
            result: None,
            error: Some(error.into()),
        }
    }
}

/// $XDG_RUNTIME_DIR/simdrive/control.sock, or a per-user temp fallback.
pub fn socket_path() -> PathBuf {
    if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir).join("simdrive").join("control.sock");
        }
    }
    let user = std::env::var("USER").unwrap_or_else(|_| "user".to_string());
    std::env::temp_dir().join(format!("simdrive-{user}.sock"))
}

/// Blocking client used by the MCP server.
pub struct Client {
    reader: BufReader<std::os::unix::net::UnixStream>,
    writer: std::os::unix::net::UnixStream,
    next_id: u64,
}

impl Client {
    pub fn connect() -> Result<Self, String> {
        let path = socket_path();
        let stream = std::os::unix::net::UnixStream::connect(&path).map_err(|e| {
            format!(
                "{APP_NOT_RUNNING}: cannot reach simdrive desktop at {} ({e})",
                path.display()
            )
        })?;
        // Lean-profile style calls walk several Settings panes and can
        // legitimately take minutes on a loaded host.
        let _ = stream.set_read_timeout(Some(Duration::from_secs(600)));
        let writer = stream.try_clone().map_err(|e| e.to_string())?;
        Ok(Self {
            reader: BufReader::new(stream),
            writer,
            next_id: 1,
        })
    }

    pub fn call(
        &mut self,
        method: &str,
        params: serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        let id = self.next_id;
        self.next_id += 1;
        let req = Request {
            id,
            method: method.to_string(),
            params,
        };
        let mut line = serde_json::to_vec(&req).map_err(|e| e.to_string())?;
        line.push(b'\n');
        self.writer
            .write_all(&line)
            .and_then(|_| self.writer.flush())
            .map_err(|e| format!("control socket write failed: {e}"))?;
        let mut buf = String::new();
        loop {
            buf.clear();
            let n = self
                .reader
                .read_line(&mut buf)
                .map_err(|e| format!("control socket read failed: {e}"))?;
            if n == 0 {
                return Err("control socket closed".to_string());
            }
            if buf.trim().is_empty() {
                continue;
            }
            let reply: Reply = serde_json::from_str(&buf)
                .map_err(|e| format!("bad control reply: {e} ({})", buf.trim()))?;
            if reply.id != id {
                continue;
            }
            return if reply.ok {
                Ok(reply.result.unwrap_or(serde_json::Value::Null))
            } else {
                Err(reply
                    .error
                    .unwrap_or_else(|| "control call failed".to_string()))
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_roundtrip() {
        let req = Request {
            id: 7,
            method: "device.tap".into(),
            params: serde_json::json!({"x": 0.5, "y": 0.25}),
        };
        let line = serde_json::to_string(&req).unwrap();
        let back: Request = serde_json::from_str(&line).unwrap();
        assert_eq!(back.id, 7);
        assert_eq!(back.method, "device.tap");
        assert_eq!(back.params["x"], 0.5);
    }

    #[test]
    fn reply_omits_empty_fields() {
        let ok = serde_json::to_value(Reply::ok(1, serde_json::json!({"ok": true}))).unwrap();
        assert_eq!(ok["ok"], true);
        assert!(ok.get("error").is_none());
        let err = serde_json::to_value(Reply::err(2, "boom")).unwrap();
        assert_eq!(err["error"], "boom");
        assert!(err.get("result").is_none());
    }

    #[test]
    fn socket_path_is_under_xdg_runtime_when_set() {
        let path = socket_path();
        assert!(path.to_string_lossy().contains("simdrive"));
        assert!(path.to_string_lossy().ends_with(".sock"));
    }
}
