//! simdrive desktop backend (Tauri shell).
//!
//! Rust owns all simbox/stream work via simdrive-core:
//! - worker thread runs CliActions; events go to the frontend as "simdrive://cli".
//! - stream thread decodes serve frames; the latest raw JPEG is served at
//!   stream://localhost/latest.jpg and "simdrive://frame" carries {seq,w,h}.
//!   The frontend <canvas> loads that URL, so WebKit mixed-content rules for
//!   ws:// never apply.
//! - pointer/text/key input goes through stream_* commands into LiveCmd.
//! - serve tokens never leave except via serve_info IPC and are never logged.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Serialize;
use simdrive_core::arbiter::{self, Mode};
use simdrive_core::config::Config;
use simdrive_core::simbox::{DeviceBackend, DeviceInfo, SimboxBackend};
use simdrive_core::stream::{
    FrameSlot, H264Frame, LiveCmd, StreamCodec, StreamEvent, StreamParams,
};
use simdrive_core::worker::{CliAction, CliEvent};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};
use simdrive_core::icon;
use tauri::{Emitter, Manager};

mod bridge;

struct WorkerTx(mpsc::Sender<CliAction>);
struct LatestJpeg(Arc<Mutex<Vec<u8>>>);
struct StreamHandle {
    cmd_tx: mpsc::Sender<LiveCmd>,
    stop: Arc<AtomicBool>,
    slot: FrameSlot,
}
struct StreamState(Mutex<Option<StreamHandle>>);

#[derive(Clone, Default)]
struct ThumbCache(Arc<Mutex<HashMap<String, ThumbEntry>>>);
struct ThumbEntry {
    at: Instant,
    version: u64,
    png: Vec<u8>,
}
struct ThumbVersion(Arc<AtomicU64>);

#[derive(Serialize)]
struct ServeInfo {
    host: String,
    token: String,
    device_id: String,
}

// ---------- helpers ----------

fn get_str(v: &serde_json::Value, key: &str) -> Option<String> {
    v.get(key).and_then(|x| x.as_str()).map(|s| s.to_string())
}
fn get_bool(v: &serde_json::Value, key: &str) -> bool {
    v.get(key).and_then(|x| x.as_bool()).unwrap_or(false)
}
fn get_i64(v: &serde_json::Value, key: &str) -> Option<i64> {
    v.get(key).and_then(|x| x.as_i64())
}
fn get_u64(v: &serde_json::Value, key: &str) -> Option<u64> {
    v.get(key).and_then(|x| x.as_u64())
}
fn get_f32(v: &serde_json::Value, key: &str) -> Option<f32> {
    v.get(key).and_then(|x| x.as_f64()).map(|x| x as f32)
}

fn action_from(kind: &str, p: &serde_json::Value) -> Result<CliAction, String> {
    let dev = || get_str(p, "device").ok_or_else(|| "missing device".to_string());
    Ok(match kind {
        "devices" => CliAction::Devices,
        "presets" => CliAction::Presets,
        "models" => CliAction::Models(get_str(p, "platform").unwrap_or_default()),
        "gpus" => CliAction::Gpus,
        "hostInfo" => CliAction::HostInfo,
        "boot" => CliAction::Boot(dev()?),
        "createAndBoot" => CliAction::CreateAndBoot(dev()?),
        "createFull" => CliAction::CreateFull(
            dev()?,
            get_str(p, "preset"),
            get_str(p, "model"),
            get_str(p, "gpu"),
        ),
        "quickEnter" => CliAction::QuickEnter(dev()?),
        "stop" => CliAction::Stop(dev()?),
        "delete" => CliAction::Delete(dev()?, get_bool(p, "stopFirst")),
        "serveStart" => CliAction::ServeStart(get_str(p, "device")),
        "serveStop" => CliAction::ServeStop,
        "serveLink" => CliAction::ServeLink(get_bool(p, "control")),
        "snapshot" => CliAction::Snapshot(dev()?),
        "screenshotSave" => CliAction::ScreenshotSave(dev()?, get_str(p, "dir")),
        "screenshotFrame" => CliAction::ScreenshotFrame(dev()?),
        "tapTarget" => CliAction::TapTarget(dev()?, get_str(p, "target").unwrap_or_default()),
        "tapLong" => CliAction::TapLong(
            dev()?,
            get_str(p, "target").unwrap_or_default(),
            get_u64(p, "ms").unwrap_or(600),
        ),
        "typeFull" => CliAction::TypeFull(
            dev()?,
            get_str(p, "text").unwrap_or_default(),
            get_str(p, "into").filter(|s| !s.is_empty()),
            get_bool(p, "clear"),
            get_bool(p, "submit"),
            get_bool(p, "keys"),
        ),
        "swipeDir" => CliAction::SwipeDir(dev()?, get_str(p, "dir").unwrap_or_default()),
        "swipeCoords" => CliAction::SwipeCoords(
            dev()?,
            get_i64(p, "x1").unwrap_or(0) as i32,
            get_i64(p, "y1").unwrap_or(0) as i32,
            get_i64(p, "x2").unwrap_or(0) as i32,
            get_i64(p, "y2").unwrap_or(0) as i32,
            get_u64(p, "ms").map(|x| x as u32),
        ),
        "pointer" => CliAction::Pointer(
            dev()?,
            get_str(p, "action").unwrap_or_default(),
            get_f32(p, "nx"),
            get_f32(p, "ny"),
            get_i64(p, "dx").map(|x| x as i32),
            get_i64(p, "dy").map(|x| x as i32),
        ),
        "trackpad" => CliAction::Trackpad(dev()?, get_bool(p, "on")),
        "button" => CliAction::Button(dev()?, get_str(p, "button").unwrap_or_default()),
        "launch" => CliAction::Launch(dev()?, get_str(p, "bundleId").unwrap_or_default()),
        "launchTerminate" => {
            CliAction::LaunchTerminate(dev()?, get_str(p, "bundleId").unwrap_or_default())
        }
        "install" => CliAction::Install(dev()?, get_str(p, "path").unwrap_or_default()),
        "setSiri" => CliAction::SetSiri(dev()?, get_bool(p, "enabled")),
        "leanProfile" => CliAction::LeanProfile(dev()?),
        "freeze" => CliAction::Freeze(dev()?),
        "thaw" => CliAction::Thaw(dev()?),
        "openUrl" => CliAction::OpenUrl(dev()?, get_str(p, "url").unwrap_or_default()),
        "biometric" => CliAction::Biometric(dev()?, get_str(p, "action").unwrap_or_default()),
        "rotate" => CliAction::Rotate(dev()?, get_str(p, "dir").unwrap_or_default()),
        "orientation" => CliAction::Orientation(dev()?, get_str(p, "target")),
        "fidelity" => CliAction::Fidelity(dev()?, get_str(p, "level")),
        "foldPosture" => CliAction::FoldPosture(dev()?, get_str(p, "posture").unwrap_or_default()),
        "foldAngle" => CliAction::FoldAngle(dev()?, get_i64(p, "angle").unwrap_or(0) as i32),
        "crown" => CliAction::Crown(dev()?, get_i64(p, "delta").unwrap_or(0) as i32),
        "gesture" => CliAction::Gesture(dev()?, get_str(p, "kind").unwrap_or_default()),
        "pair" => CliAction::Pair(
            get_str(p, "watch").unwrap_or_default(),
            get_str(p, "phone").unwrap_or_default(),
        ),
        "unpair" => CliAction::Unpair(get_str(p, "id").unwrap_or_default()),
        "pairs" => CliAction::Pairs,
        "pairsActivate" => CliAction::PairsActivate(get_str(p, "id").unwrap_or_default()),
        "pairsTogether" => {
            CliAction::PairsTogether(get_str(p, "id").unwrap_or_default(), get_bool(p, "on"))
        }
        "benchmark" => CliAction::Benchmark(dev()?),
        "aotStatus" => CliAction::AotStatus,
        "runtimeList" => CliAction::RuntimeList,
        "statusText" => CliAction::StatusText,
        "devStatusText" => CliAction::DevStatusText,
        "duoStatusText" => CliAction::DuoStatusText,
        "setupXcode" => CliAction::SetupXcode(get_str(p, "path").unwrap_or_default()),
        "gpuSet" => CliAction::GpuSet(
            dev()?,
            get_str(p, "selector").unwrap_or_else(|| "auto".into()),
        ),
        "console" => CliAction::Console(
            p.get("args")
                .and_then(|a| a.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default(),
        ),
        other => return Err(format!("unknown action kind: {other}")),
    })
}

fn cli_event_json(ev: &CliEvent) -> serde_json::Value {
    match ev {
        CliEvent::Devices(v) => serde_json::json!({"kind": "devices", "devices": v}),
        CliEvent::Presets(v) => serde_json::json!({"kind": "presets", "presets": v}),
        CliEvent::Models(v) => serde_json::json!({"kind": "models", "models": v}),
        CliEvent::Gpus(v) => serde_json::json!({"kind": "gpus", "gpus": v}),
        CliEvent::Snapshot(name, snap) => {
            serde_json::json!({"kind": "snapshot", "device": name, "snapshot": snap})
        }
        CliEvent::FramePng(_) => serde_json::json!({"kind": "framePng"}),
        CliEvent::ConsoleOutput(title, text) => {
            serde_json::json!({"kind": "console", "title": title, "text": text})
        }
        CliEvent::Pairs(v) => serde_json::json!({"kind": "pairs", "pairs": v}),
        CliEvent::Log(msg) => serde_json::json!({"kind": "log", "msg": msg}),
        CliEvent::Done => serde_json::json!({"kind": "done"}),
    }
}

// ---------- commands ----------

#[tauri::command]
async fn list_devices() -> Result<Vec<DeviceInfo>, String> {
    tauri::async_runtime::spawn_blocking(|| SimboxBackend.list_devices())
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn serve_info(device: Option<String>) -> Result<ServeInfo, String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<ServeInfo, String> {
        let backend = SimboxBackend;
        let (host, token) = backend
            .serve_status()
            .ok_or_else(|| "serve not running; start it from simdrive".to_string())?;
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
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn run_action(
    state: tauri::State<'_, WorkerTx>,
    kind: String,
    payload: Option<serde_json::Value>,
) -> Result<(), String> {
    let p = payload.unwrap_or(serde_json::Value::Null);
    let action = action_from(&kind, &p)?;
    state
        .0
        .send(action)
        .map_err(|e| format!("worker gone: {e}"))
}

#[tauri::command]
fn set_current_device(agent: tauri::State<'_, bridge::AgentState>, device: Option<String>) {
    agent.set_current(device);
}

#[tauri::command]
fn agent_result(
    agent: tauri::State<'_, bridge::AgentState>,
    id: u64,
    ok: bool,
    result: Option<serde_json::Value>,
    error: Option<String>,
) {
    agent.complete(simdrive_core::control::Reply {
        id,
        ok,
        result,
        error,
    });
}

#[tauri::command]
async fn device_locked(device: String) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || SimboxBackend.is_locked(&device))
        .await
        .map_err(|e| e.to_string())?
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

/// On X11, GTK's set_icon only updates the legacy WM_HINTS pixmap; panels
/// like XFCE's tasklist read the _NET_WM_ICON property instead. Publish a
/// multi-size ARGB icon list directly on the toplevel X11 window.
#[cfg(target_os = "linux")]
fn apply_linux_window_icon(win: &tauri::WebviewWindow, rgba: &image::RgbaImage) {
    use gtk::glib::translate::ToGlibPtr;
    use gtk::prelude::*;
    let is_x11 = match std::env::var("GDK_BACKEND").ok().as_deref() {
        Some("x11") => true,
        Some("wayland") => false,
        _ => std::env::var_os("WAYLAND_DISPLAY").is_none(),
    };
    if !is_x11 {
        return;
    }
    let Ok(gtk_win) = win.gtk_window() else {
        return;
    };
    let data = std::sync::Arc::new(x11_icon_data(rgba));
    let apply = move |gdk_win: &gtk::gdk::Window| {
        let raw: *mut gtk::gdk::ffi::GdkWindow = gdk_win.to_glib_none().0;
        #[link(name = "gdk-3")]
        extern "C" {
            fn gdk_x11_window_get_xid(window: *mut std::ffi::c_void) -> u64;
        }
        let xid = unsafe { gdk_x11_window_get_xid(raw as *mut std::ffi::c_void) };
        if xid == 0 {
            return;
        }
        unsafe { set_x11_prop(xid, &data) };
        // Re-apply once the event loop has mapped the window: GTK/WM setup
        // during startup can reset window properties.
        let later = data.clone();
        gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(400), move || {
            unsafe { set_x11_prop(xid, &later) };
        });
    };
    if let Some(gdk_win) = gtk_win.window() {
        apply(&gdk_win);
    } else {
        // Not realized yet: apply as soon as GTK creates the GdkWindow.
        gtk_win.connect_realize(move |w| {
            if let Some(gdk_win) = w.window() {
                apply(&gdk_win);
            }
        });
    }
}

/// Pixels laid out the way _NET_WM_ICON expects: for each size, width,
/// height, then width*height ARGB values (CARDINAL, one per Xlib long).
#[cfg(target_os = "linux")]
fn x11_icon_data(rgba: &image::RgbaImage) -> Vec<u64> {
    let mut data = Vec::new();
    for size in [16u32, 32, 48, 64, 128, 256] {
        let resized = if rgba.width() == size && rgba.height() == size {
            rgba.clone()
        } else {
            image::imageops::resize(rgba, size, size, image::imageops::FilterType::Lanczos3)
        };
        data.push(size as u64);
        data.push(size as u64);
        for p in resized.pixels() {
            let [r, g, b, a] = p.0;
            data.push(((a as u64) << 24) | ((r as u64) << 16) | ((g as u64) << 8) | b as u64);
        }
    }
    data
}

#[cfg(target_os = "linux")]
unsafe fn set_x11_prop(xid: u64, data: &[u64]) {
    use std::ffi::c_void;
    type XErrorHandler = Option<extern "C" fn(*mut c_void, *mut c_void) -> i32>;
    #[link(name = "X11")]
    extern "C" {
        fn XOpenDisplay(name: *const i8) -> *mut c_void;
        fn XInternAtom(dpy: *mut c_void, name: *const i8, only_if_exists: i32) -> u64;
        fn XChangeProperty(
            dpy: *mut c_void,
            w: u64,
            prop: u64,
            typ: u64,
            format: i32,
            mode: i32,
            data: *const u8,
            nelements: i32,
        ) -> i32;
        fn XSync(dpy: *mut c_void, discard: i32) -> i32;
        fn XCloseDisplay(dpy: *mut c_void) -> i32;
        fn XSetErrorHandler(handler: XErrorHandler) -> XErrorHandler;
    }
    // A window closing mid-startup must not trip Xlib's default fatal handler.
    extern "C" fn ignore_x_error(_: *mut c_void, _: *mut c_void) -> i32 {
        0
    }
    let dpy = XOpenDisplay(std::ptr::null());
    if dpy.is_null() {
        return;
    }
    let atom = XInternAtom(dpy, b"_NET_WM_ICON\0".as_ptr() as *const i8, 0);
    let old_handler = XSetErrorHandler(Some(ignore_x_error));
    // format 32 expects an array of C longs (one 32-bit value per long on LP64).
    XChangeProperty(
        dpy,
        xid,
        atom,
        6, // XA_CARDINAL
        32,
        0, // PropModeReplace
        data.as_ptr() as *const u8,
        data.len() as i32,
    );
    XSync(dpy, 0);
    XSetErrorHandler(old_handler);
    XCloseDisplay(dpy);
}

#[tauri::command]
fn config_get() -> Config {
    simdrive_core::config::load()
}

#[tauri::command]
fn config_set(config: Config) -> Result<(), String> {
    simdrive_core::config::save(&config)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn stream_connect(
    app: tauri::AppHandle,
    state: tauri::State<'_, StreamState>,
    latest: tauri::State<'_, LatestJpeg>,
    device: Option<String>,
    width: Option<u32>,
    fps: Option<u32>,
    host: Option<String>,
    token: Option<String>,
    codec: Option<String>,
) -> Result<(), String> {
    if let Some(old) = state.0.lock().unwrap().take() {
        old.stop.store(true, Ordering::SeqCst);
        let _ = old.cmd_tx.send(LiveCmd::Shutdown);
    }
    let (cmd_tx, cmd_rx) = mpsc::channel::<LiveCmd>();
    let (ev_tx, ev_rx) = mpsc::channel::<StreamEvent>();
    let frame_slot = FrameSlot::new();
    let params = StreamParams {
        width: width.unwrap_or(900),
        fps: fps.unwrap_or(20),
        host,
        token,
        codec: if codec.as_deref() == Some("h264") {
            StreamCodec::H264
        } else {
            StreamCodec::Jpeg
        },
    };
    let _ = simdrive_core::stream::spawn(
        cmd_rx,
        frame_slot.clone(),
        ev_tx,
        device,
        params,
        Arc::new(|| {}),
    );
    let stop = Arc::new(AtomicBool::new(false));
    let stop2 = stop.clone();
    let seq = Arc::new(AtomicU64::new(0));
    let latest_inner = latest.0.clone();
    let forward_slot = frame_slot.clone();
    let app2 = app.clone();
    std::thread::spawn(move || {
        while !stop2.load(Ordering::SeqCst) {
            if let Some(f) = forward_slot.take() {
                let s = seq.fetch_add(1, Ordering::SeqCst) + 1;
                if let Ok(mut slot) = latest_inner.lock() {
                    *slot = f.jpeg.clone();
                }
                let _ = app2.emit(
                    "simdrive://frame",
                    serde_json::json!({"seq": s, "w": f.w, "h": f.h}),
                );
            }
            while let Ok(ev) = ev_rx.try_recv() {
                let payload = match &ev {
                    StreamEvent::Log(m) => serde_json::json!({"type": "log", "msg": m}),
                    StreamEvent::Hello(v) => serde_json::json!({"type": "hello", "value": v}),
                    StreamEvent::State(v) => serde_json::json!({"type": "state", "value": v}),
                    StreamEvent::Connected => serde_json::json!({"type": "connected"}),
                    StreamEvent::Disconnected(m) => {
                        serde_json::json!({"type": "disconnected", "msg": m})
                    }
                };
                let _ = app2.emit("simdrive://stream", payload);
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    });
    *state.0.lock().unwrap() = Some(StreamHandle {
        cmd_tx,
        stop,
        slot: frame_slot,
    });
    Ok(())
}

/// Encode a batch of H.264 access units for the WebCodecs pump.
///
/// Header: u64LE latest-seq, u32LE count.
/// Record: u64LE seq, u8 flags (bit0 key), u16LE w, u16LE h, u64LE ts-us,
/// u32LE len, Annex B bytes.
fn encode_h264_batch(latest: u64, frames: &[(u64, H264Frame)]) -> Vec<u8> {
    let body: usize = frames
        .iter()
        .map(|(_, f)| 25usize.saturating_add(f.data.len()))
        .sum();
    let mut out = Vec::with_capacity(12 + body);
    out.extend_from_slice(&latest.to_le_bytes());
    out.extend_from_slice(&(frames.len() as u32).to_le_bytes());
    for (seq, f) in frames {
        out.extend_from_slice(&seq.to_le_bytes());
        out.push(u8::from(f.key));
        out.extend_from_slice(&f.w.to_le_bytes());
        out.extend_from_slice(&f.h.to_le_bytes());
        out.extend_from_slice(&f.ts.to_le_bytes());
        out.extend_from_slice(&(f.data.len() as u32).to_le_bytes());
        out.extend_from_slice(&f.data);
    }
    out
}

#[tauri::command]
fn stream_h264_poll(state: tauri::State<'_, StreamState>, since: u64) -> tauri::ipc::Response {
    let slot = state
        .0
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|h| h.slot.clone()));
    let Some(slot) = slot else {
        return tauri::ipc::Response::new(encode_h264_batch(0, &[]));
    };
    let (latest, frames) = slot.h264_since(since, 64, 8 * 1024 * 1024);
    tauri::ipc::Response::new(encode_h264_batch(latest, &frames))
}

#[tauri::command]
fn stream_disconnect(state: tauri::State<'_, StreamState>) {
    if let Some(old) = state.0.lock().unwrap().take() {
        old.stop.store(true, Ordering::SeqCst);
        let _ = old.cmd_tx.send(LiveCmd::Shutdown);
    }
}

fn send_cmd(state: &StreamState, cmd: LiveCmd) -> Result<(), String> {
    let guard = state.0.lock().unwrap();
    match &*guard {
        Some(h) => h.cmd_tx.send(cmd).map_err(|e| format!("stream gone: {e}")),
        None => Err("no active stream".to_string()),
    }
}

#[tauri::command]
fn stream_touch(
    state: tauri::State<'_, StreamState>,
    phase: String,
    x: f64,
    y: f64,
) -> Result<(), String> {
    let cmd = match phase.as_str() {
        "down" => LiveCmd::TouchDown(x as f32, y as f32),
        "move" => LiveCmd::TouchMove(x as f32, y as f32),
        _ => LiveCmd::TouchUp(x as f32, y as f32),
    };
    send_cmd(&state, cmd)
}

#[tauri::command]
fn stream_text(state: tauri::State<'_, StreamState>, text: String) -> Result<(), String> {
    send_cmd(&state, LiveCmd::Text(text))
}

#[tauri::command]
fn stream_key(state: tauri::State<'_, StreamState>, code: u32, down: bool) -> Result<(), String> {
    send_cmd(&state, LiveCmd::Key(code, down))
}

#[tauri::command]
fn stream_wheel(
    state: tauri::State<'_, StreamState>,
    dx: f64,
    dy: f64,
    x: f64,
    y: f64,
) -> Result<(), String> {
    send_cmd(
        &state,
        LiveCmd::Wheel(dx as f32, dy as f32, x as f32, y as f32),
    )
}

#[tauri::command]
fn stream_keyframe(state: tauri::State<'_, StreamState>) -> Result<(), String> {
    send_cmd(&state, LiveCmd::KeyFrame)
}

fn safe_thumb_key(key: &str) -> String {
    key.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Screenshot a running device for the Home grid. Frames are cached for
/// 12 s per device; the HTTP protocol below serves the cached PNG, so the
/// frontend never touches the filesystem or the serve token.
#[tauri::command]
async fn thumb_get(
    cache: tauri::State<'_, ThumbCache>,
    version: tauri::State<'_, ThumbVersion>,
    device: String,
    key: String,
) -> Result<u64, String> {
    const TTL: Duration = Duration::from_secs(12);
    if let Ok(g) = cache.0.lock() {
        if let Some(e) = g.get(&key) {
            if e.at.elapsed() < TTL {
                return Ok(e.version);
            }
        }
    }
    let inner = cache.0.clone();
    let ver = version.0.clone();
    let key2 = key.clone();
    tauri::async_runtime::spawn_blocking(move || -> Result<u64, String> {
        let dir = std::env::temp_dir().join("simdrive-thumbs");
        std::fs::create_dir_all(&dir).map_err(|e| format!("thumb dir: {e}"))?;
        let file = dir.join(format!(
            "{}-{}.png",
            std::process::id(),
            safe_thumb_key(&key2)
        ));
        let res = SimboxBackend.screenshot(&device, &file, Some(5));
        let bytes = std::fs::read(&file).ok();
        let _ = std::fs::remove_file(&file);
        res?;
        let bytes = bytes.ok_or_else(|| "thumbnail file missing".to_string())?;
        if bytes.is_empty() {
            return Err("thumbnail was empty".to_string());
        }
        let v = ver.fetch_add(1, Ordering::SeqCst) + 1;
        if let Ok(mut g) = inner.lock() {
            g.insert(
                key2,
                ThumbEntry {
                    at: Instant::now(),
                    version: v,
                    png: bytes,
                },
            );
        }
        Ok(v)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn thumb_clear(cache: tauri::State<'_, ThumbCache>) {
    if let Ok(mut g) = cache.0.lock() {
        g.clear();
    }
}

fn decode_base64(input: &str) -> Result<Vec<u8>, String> {
    fn val(b: u8) -> Result<u8, String> {
        match b {
            b'A'..=b'Z' => Ok(b - b'A'),
            b'a'..=b'z' => Ok(b - b'a' + 26),
            b'0'..=b'9' => Ok(b - b'0' + 52),
            b'+' => Ok(62),
            b'/' => Ok(63),
            _ => Err("invalid base64 character".to_string()),
        }
    }
    let bytes: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let mut out = Vec::with_capacity(bytes.len() * 3 / 4);
    for chunk in bytes.chunks(4) {
        let mut vals = [0u8; 4];
        let mut pad = 0usize;
        for (i, &b) in chunk.iter().enumerate() {
            if b == b'=' {
                pad += 1;
            } else {
                vals[i] = val(b)?;
            }
        }
        let n = ((vals[0] as u32) << 18)
            | ((vals[1] as u32) << 12)
            | ((vals[2] as u32) << 6)
            | vals[3] as u32;
        out.push((n >> 16) as u8);
        if pad < 2 {
            out.push((n >> 8) as u8);
        }
        if pad < 1 {
            out.push(n as u8);
        }
    }
    Ok(out)
}

/// Save a session recording (base64 from the frontend MediaRecorder) into
/// the configured screenshot dir, or ~/Videos/simdrive.
#[tauri::command]
async fn save_recording(name: String, data: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<String, String> {
        let bytes = decode_base64(&data)?;
        if bytes.is_empty() {
            return Err("recording was empty".to_string());
        }
        let mut safe: String = name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                    c
                } else {
                    '-'
                }
            })
            .collect();
        while safe.starts_with('.') {
            safe.remove(0);
        }
        let file_name = if safe.is_empty() {
            "recording.webm".to_string()
        } else {
            safe
        };
        let cfg = simdrive_core::config::load();
        let dir = match cfg.screenshot_dir {
            Some(d) if !d.trim().is_empty() => PathBuf::from(d),
            _ => simdrive_core::simbox::home_dir().join("Videos/simdrive"),
        };
        std::fs::create_dir_all(&dir).map_err(|e| format!("recording dir: {e}"))?;
        let path = dir.join(&file_name);
        std::fs::write(&path, &bytes).map_err(|e| format!("write recording: {e}"))?;
        Ok(path.to_string_lossy().into_owned())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn open_path(path: String) -> Result<(), String> {
    std::process::Command::new("xdg-open")
        .arg(&path)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("xdg-open: {e}"))
}

fn data_home() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg);
        }
    }
    simdrive_core::simbox::home_dir().join(".local/share")
}

fn desktop_entry(exec: &str) -> String {
    let q = '"';
    let exec_field = if exec.contains(' ') {
        format!("{q}{exec}{q}")
    } else {
        exec.to_string()
    };
    format!("[Desktop Entry]\nType=Application\nName=simdrive\nGenericName=iOS Simulator Viewer\nComment=Viewer and co-driver for simbox iOS simulators\nExec={exec_field}\nIcon=simdrive\nTerminal=false\nCategories=Development;Utility;\nKeywords=ios;simulator;simbox;viewer;\nStartupWMClass=simdrive-desktop\nStartupNotify=true\n")
}

#[tauri::command]
fn install_desktop() -> Result<Vec<String>, String> {
    let exe = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .to_string_lossy()
        .to_string();
    let entry = desktop_entry(&exe);
    let data = data_home();
    let apps = data.join("applications/simdrive.desktop");
    let desktop = simdrive_core::simbox::home_dir().join("Desktop/simdrive.desktop");
    for p in [&apps, &desktop] {
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    let cfg = simdrive_core::config::load();
    std::fs::write(&apps, &entry).map_err(|e| e.to_string())?;
    let mut written = vec![apps.to_string_lossy().into_owned()];
    for p in icon::install_theme_icons(&cfg)? {
        written.push(p.to_string_lossy().into_owned());
    }
    std::fs::write(&desktop, &entry).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&desktop, std::fs::Permissions::from_mode(0o755));
    }
    written.push(desktop.to_string_lossy().into_owned());
    Ok(written)
}

fn main() {
    let (act_tx, act_rx) = mpsc::channel::<CliAction>();
    let act_rx = Arc::new(Mutex::new(Some(act_rx)));
    let latest = LatestJpeg(Arc::new(Mutex::new(Vec::new())));
    let latest_for_proto = latest.0.clone();
    let thumbs = ThumbCache::default();
    let thumbs_for_proto = thumbs.clone();
    let agent = bridge::AgentState::default();
    let agent_for_setup = agent.clone();
    tauri::Builder::default()
        .manage(WorkerTx(act_tx))
        .manage(agent)
        .manage(latest)
        .manage(StreamState(Mutex::new(None)))
        .manage(thumbs)
        .manage(ThumbVersion(Arc::new(AtomicU64::new(0))))
        .register_uri_scheme_protocol("stream", move |_ctx, _request| {
            let data = latest_for_proto
                .lock()
                .map(|g| g.clone())
                .unwrap_or_default();
            if data.is_empty() {
                return tauri::http::Response::builder()
                    .status(404)
                    .header("content-type", "text/plain")
                    .header("access-control-allow-origin", "*")
                    .body(Vec::<u8>::new())
                    .unwrap();
            }
            tauri::http::Response::builder()
                .status(200)
                .header("content-type", "image/jpeg")
                .header("cache-control", "no-store")
                .header("access-control-allow-origin", "*")
                .body(data)
                .unwrap()
        })
        .register_uri_scheme_protocol("thumb", move |_ctx, request| {
            let key = request
                .uri()
                .path()
                .trim_start_matches('/')
                .trim_end_matches(".png")
                .to_string();
            let data = thumbs_for_proto
                .0
                .lock()
                .ok()
                .and_then(|g| g.get(&key).map(|e| e.png.clone()))
                .unwrap_or_default();
            if data.is_empty() {
                return tauri::http::Response::builder()
                    .status(404)
                    .header("content-type", "text/plain")
                    .header("cache-control", "no-store")
                    .header("access-control-allow-origin", "*")
                    .body(Vec::<u8>::new())
                    .unwrap();
            }
            tauri::http::Response::builder()
                .status(200)
                .header("content-type", "image/png")
                .header("cache-control", "no-store")
                .header("access-control-allow-origin", "*")
                .body(data)
                .unwrap()
        })
        .invoke_handler(tauri::generate_handler![
            list_devices,
            serve_info,
            run_action,
            gate_mode,
            gate_takeover,
            gate_release,
            set_current_device,
            device_locked,
            agent_result,
            config_get,
            config_set,
            stream_connect,
            stream_disconnect,
            stream_h264_poll,
            thumb_get,
            thumb_clear,
            stream_touch,
            stream_text,
            stream_key,
            stream_wheel,
            stream_keyframe,
            open_path,
            save_recording,
            install_desktop
        ])
        .setup(move |app| {
            let rx = act_rx
                .lock()
                .unwrap()
                .take()
                .expect("worker receiver available once");
            let (ev_tx, ev_rx) = mpsc::channel::<CliEvent>();
            let _ = simdrive_core::worker::spawn(rx, ev_tx, Arc::new(|| {}));
            // Follow the configured custom icon (built-in icon otherwise).
            if let Some(win) = app.get_webview_window("main") {
                let cfg = simdrive_core::config::load();
                let png = icon::active_png(&cfg);
                if let Ok(img) = image::load_from_memory(&png) {
                    let rgba = img.to_rgba8();
                    let (w, h) = (rgba.width(), rgba.height());
                    let raw = rgba.clone().into_raw();
                    let img = tauri::image::Image::new_owned(raw, w, h);
                    let _ = win.set_icon(img);
                    #[cfg(target_os = "linux")]
                    apply_linux_window_icon(&win, &rgba);
                }
            }
            let handle = app.handle().clone();
            bridge::spawn(handle.clone(), agent_for_setup.clone());
            std::thread::spawn(move || {
                while let Ok(ev) = ev_rx.recv() {
                    let _ = handle.emit("simdrive://cli", cli_event_json(&ev));
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running simdrive desktop");
}
