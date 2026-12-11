//! simdrive desktop shell (Tauri). Rust backend = simdrive-core.
//! The frontend streams JPEG frames directly from the x86sim serve
//! WebSocket (same protocol as src/docs/PROTOCOL.md); this process only
//! supplies device info, the serve endpoint + token, and the takeover gate.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Serialize;
use simdrive_core::arbiter::{self, Mode};
use simdrive_core::simbox::{DeviceBackend, DeviceInfo, SimboxBackend};

#[derive(Serialize)]
struct ServeInfo {
    host: String,
    token: String,
    device_id: String,
}

#[tauri::command]
fn list_devices() -> Result<Vec<DeviceInfo>, String> {
    SimboxBackend.list_devices()
}

#[tauri::command]
fn serve_info(device: Option<String>) -> Result<ServeInfo, String> {
    let backend = SimboxBackend;
    let (host, token) = backend
        .serve_status()
        .ok_or_else(|| "serve not running; start it from simdrive or simbox".to_string())?;
    let devices = backend.list_devices()?;
    let chosen = match &device {
        Some(name) => devices.iter().find(|d| &d.name == name),
        None => devices.first(),
    }
    .ok_or_else(|| "no devices".to_string())?;
    Ok(ServeInfo {
        host,
        token,
        device_id: chosen.id.clone(),
    })
}

#[tauri::command]
fn gate_mode() -> String {
    arbiter::load().mode.as_str().to_string()
}

#[tauri::command]
fn gate_takeover(device: Option<String>) -> String {
    let _ = arbiter::save(Mode::Human, device.as_deref());
    "human".to_string()
}

#[tauri::command]
fn gate_release(device: Option<String>) -> String {
    let _ = arbiter::save(Mode::Agent, device.as_deref());
    "agent".to_string()
}

#[tauri::command]
fn simbox_console(args: Vec<String>) -> Result<String, String> {
    let out = SimboxBackend.console(&args)?;
    Ok(simdrive_core::simbox::redact_tokens(&out))
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            list_devices,
            serve_info,
            gate_mode,
            gate_takeover,
            gate_release,
            simbox_console
        ])
        .run(tauri::generate_context!())
        .expect("error while running simdrive desktop");
}
