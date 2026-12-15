//! Control-socket bridge between the simdrive desktop app and the MCP server.
//!
//! The MCP process connects to a Unix socket; each request is either handled
//! here with simbox (device tools) or forwarded to the frontend as a
//! "simdrive://agent" event and answered through the agent_result command
//! (ui tools, which drive the visible agent cursor).

use serde_json::Value;
use simdrive_core::arbiter::{self, Mode};
use simdrive_core::control::{self, Reply, Request, HUMAN_DRIVING};
use simdrive_core::simbox::{DeviceBackend, SimboxBackend};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

/// Shared with Tauri commands: the open device and pending UI requests.
#[derive(Clone, Default)]
pub struct AgentState {
    current: Arc<Mutex<Option<String>>>,
    pending: Arc<Mutex<HashMap<u64, mpsc::Sender<Reply>>>>,
    next_id: Arc<AtomicU64>,
}

impl AgentState {
    pub fn set_current(&self, device: Option<String>) {
        if let Ok(mut cur) = self.current.lock() {
            *cur = device;
        }
    }

    pub fn current(&self) -> Option<String> {
        self.current.lock().ok().and_then(|g| g.clone())
    }

    /// Complete a UI request that the frontend ran.
    pub fn complete(&self, reply: Reply) {
        let tx = self
            .pending
            .lock()
            .ok()
            .and_then(|mut g| g.remove(&reply.id));
        if let Some(tx) = tx {
            let _ = tx.send(reply);
        }
    }
}

/// Listen on the control socket for the lifetime of the app.
pub fn spawn(app: AppHandle, agent: AgentState) {
    std::thread::spawn(move || {
        let path = control::socket_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        // A socket left by a crashed instance would make bind fail.
        if UnixStream::connect(&path).is_err() {
            let _ = std::fs::remove_file(&path);
        }
        let listener = match UnixListener::bind(&path) {
            Ok(l) => l,
            Err(e) => {
                eprintln!("control socket {}: {e}", path.display());
                return;
            }
        };
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
        }
        for conn in listener.incoming() {
            let Ok(conn) = conn else { continue };
            let app = app.clone();
            let agent = agent.clone();
            std::thread::spawn(move || handle(conn, app, agent));
        }
    });
}

fn handle(conn: UnixStream, app: AppHandle, agent: AgentState) {
    let Ok(mut writer) = conn.try_clone() else {
        return;
    };
    for line in BufReader::new(conn).lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Request>(&line) {
            Ok(req) => dispatch(&app, &agent, &req),
            Err(e) => Reply::err(0, format!("bad request: {e}")),
        };
        if writeln!(
            writer,
            "{}",
            serde_json::to_string(&reply).unwrap_or_default()
        )
        .is_err()
        {
            break;
        }
        let _ = writer.flush();
    }
}

fn dispatch(app: &AppHandle, agent: &AgentState, req: &Request) -> Reply {
    if !gate_allows(&req.method) {
        return Reply::err(req.id, HUMAN_DRIVING);
    }
    match run(app, agent, req) {
        Ok(v) => Reply::ok(req.id, v),
        Err(e) => Reply::err(req.id, e),
    }
}

/// Read-only calls stay available while a human drives; everything else
/// waits for the gate.
fn gate_allows(method: &str) -> bool {
    match method {
        "app.status" | "devices.list" | "device.ax" | "device.locked" | "device.screenshot"
        | "pairs.list" | "gate.claim" | "gate.release" => true,
        _ => arbiter::load().mode == Mode::Agent,
    }
}

fn set_gate(app: &AppHandle, mode: Mode, device: Option<&str>) -> Result<Value, String> {
    arbiter::save(mode, device).map_err(|e| e.to_string())?;
    let _ = app.emit("simdrive://gate", mode.as_str());
    Ok(serde_json::json!({ "gate": mode.as_str() }))
}

fn run(app: &AppHandle, agent: &AgentState, req: &Request) -> Result<Value, String> {
    let p = &req.params;
    let backend = SimboxBackend;
    let device = p
        .get("device")
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| agent.current());
    let need = || {
        device
            .clone()
            .ok_or_else(|| "no device: pass device or open one in simdrive".to_string())
    };
    match req.method.as_str() {
        "app.status" => Ok(serde_json::json!({
            "desktop": true,
            "gate": arbiter::load().mode.as_str(),
            "current": device,
        })),
        "devices.list" => {
            let devices = backend.list_devices()?;
            serde_json::to_value(devices).map_err(|e| e.to_string())
        }
        "gate.claim" => set_gate(app, Mode::Human, device.as_deref()),
        "gate.release" => set_gate(app, Mode::Agent, device.as_deref()),
        "pairs.list" => {
            let text = backend.pairs()?;
            Ok(serde_json::from_str(&text).unwrap_or(Value::String(text)))
        }
        "device.enter" => {
            let d = need()?;
            let _ = app.emit(
                "simdrive://agent-intent",
                serde_json::json!({ "kind": "enter", "device": d }),
            );
            Ok(serde_json::json!({ "queued": true, "device": d }))
        }
        "device.leave" => {
            let _ = app.emit(
                "simdrive://agent-intent",
                serde_json::json!({ "kind": "leave" }),
            );
            Ok(serde_json::json!({ "queued": true }))
        }
        "device.boot" => Ok(Value::String(backend.boot(&need()?)?)),
        "device.stop" => Ok(Value::String(backend.stop(&need()?)?)),
        "device.tap" => {
            let d = need()?;
            let x = p.get("x").and_then(Value::as_f64).ok_or("missing x")?;
            let y = p.get("y").and_then(Value::as_f64).ok_or("missing y")?;
            if !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) {
                return Err("x and y must be between 0 and 1".to_string());
            }
            let down = backend.pointer(&d, "down", Some(x as f32), Some(y as f32), None, None)?;
            let up = backend.pointer(&d, "up", Some(x as f32), Some(y as f32), None, None)?;
            Ok(serde_json::json!({ "down": down, "up": up, "x": x, "y": y }))
        }
        "device.tap_ax" => {
            let d = need()?;
            let target = p
                .get("target")
                .and_then(Value::as_str)
                .ok_or("missing target")?;
            Ok(Value::String(backend.tap_target(&d, target)?))
        }
        "device.type" => {
            let d = need()?;
            let text = p
                .get("text")
                .and_then(Value::as_str)
                .ok_or("missing text")?;
            let out = backend.type_full(
                &d,
                text,
                p.get("into").and_then(Value::as_str),
                p.get("clear").and_then(Value::as_bool).unwrap_or(false),
                p.get("submit").and_then(Value::as_bool).unwrap_or(false),
                false,
            )?;
            Ok(Value::String(out))
        }
        "device.swipe" => {
            let d = need()?;
            if let Some(dir) = p.get("dir").and_then(Value::as_str) {
                return Ok(Value::String(backend.swipe_dir(&d, dir)?));
            }
            let num = |k: &str| {
                p.get(k)
                    .and_then(Value::as_i64)
                    .ok_or_else(|| format!("missing {k}"))
            };
            let (x1, y1, x2, y2) = (num("x1")?, num("y1")?, num("x2")?, num("y2")?);
            let ms = p.get("ms").and_then(Value::as_u64).map(|m| m as u32);
            Ok(Value::String(backend.swipe_coords(
                &d, x1 as i32, y1 as i32, x2 as i32, y2 as i32, ms,
            )?))
        }
        "device.button" => {
            let d = need()?;
            let button = p
                .get("button")
                .and_then(Value::as_str)
                .ok_or("missing button")?;
            Ok(Value::String(backend.button(&d, button)?))
        }
        "device.screenshot" => {
            let d = need()?;
            let path = match p.get("path").and_then(Value::as_str) {
                Some(path) => PathBuf::from(path),
                None => {
                    let safe: String = d
                        .chars()
                        .map(|c| {
                            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                                c
                            } else {
                                '_'
                            }
                        })
                        .collect();
                    std::env::temp_dir()
                        .join("simdrive-shots")
                        .join(format!("{safe}-{}.png", arbiter::now_unix()))
                }
            };
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let out = backend.screenshot(&d, &path, None)?;
            Ok(serde_json::json!({ "path": path.to_string_lossy(), "output": out }))
        }
        "device.ax" => {
            let snap = backend.snapshot(&need()?)?;
            serde_json::to_value(snap).map_err(|e| e.to_string())
        }
        "device.locked" => Ok(serde_json::json!({
            "device": device,
            "locked": backend.is_locked(&need()?)?,
        })),
        "device.siri" => {
            let on = p
                .get("enabled")
                .and_then(Value::as_bool)
                .ok_or("missing enabled")?;
            Ok(Value::String(backend.set_siri(&need()?, on)?))
        }
        "device.lean" => Ok(Value::String(backend.lean_profile(&need()?)?)),
        "device.freeze" => Ok(Value::String(backend.freeze_device(&need()?)?)),
        "device.thaw" => Ok(Value::String(backend.thaw_device(&need()?)?)),
        "device.install" => {
            let d = need()?;
            let path = p
                .get("path")
                .and_then(Value::as_str)
                .ok_or("missing path")?;
            Ok(Value::String(backend.install(&d, path)?))
        }
        "device.launch" => {
            let d = need()?;
            let bundle = p
                .get("bundleId")
                .and_then(Value::as_str)
                .ok_or("missing bundleId")?;
            Ok(Value::String(backend.launch(&d, bundle)?))
        }
        m if m.starts_with("ui.") => ui_call(app, agent, &m[3..], p),
        other => Err(format!("unknown method: {other}")),
    }
}

/// Ask the frontend to run a UI operation (it draws the agent cursor) and
/// wait for agent_result.
fn ui_call(app: &AppHandle, agent: &AgentState, op: &str, params: &Value) -> Result<Value, String> {
    let id = agent.next_id.fetch_add(1, Ordering::SeqCst);
    let (tx, rx) = mpsc::channel::<Reply>();
    if let Ok(mut pending) = agent.pending.lock() {
        pending.insert(id, tx);
    }
    let _ = app.emit(
        "simdrive://agent",
        serde_json::json!({ "id": id, "op": op, "params": params }),
    );
    match rx.recv_timeout(Duration::from_secs(25)) {
        Ok(reply) if reply.ok => Ok(reply.result.unwrap_or(Value::Null)),
        Ok(reply) => Err(reply.error.unwrap_or_else(|| "agent op failed".to_string())),
        Err(_) => {
            if let Ok(mut pending) = agent.pending.lock() {
                pending.remove(&id);
            }
            Err("agent op timed out (is the simdrive window responsive?)".to_string())
        }
    }
}
