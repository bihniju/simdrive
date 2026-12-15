//! CLI worker thread: runs simbox actions off the UI thread and reports
//! results back as events. Sequential by design — one simbox call at a time.
//! All output text passes through token redaction before reaching the UI.

use crate::simbox::{
    home_dir, parse_pairs, redact_tokens, DeviceBackend, DeviceInfo, GpuInfo, ModelInfo, PairInfo,
    PresetInfo, SimboxBackend, Snapshot,
};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;

#[derive(Debug, Clone)]
pub enum CliAction {
    Devices,
    Boot(String),
    CreateAndBoot(String),
    CreateFull(String, Option<String>, Option<String>, Option<String>),
    QuickEnter(String),
    Stop(String),
    Delete(String, bool),
    ServeStart(Option<String>),
    ServeStop,
    ServeLink(bool),
    Snapshot(String),
    ScreenshotSave(String, Option<String>),
    ScreenshotFrame(String),
    TapTarget(String, String),
    TapLong(String, String, u64),
    #[allow(dead_code)]
    TypeText(String, String, bool),
    TypeFull(String, String, Option<String>, bool, bool, bool),
    SwipeDir(String, String),
    SwipeCoords(String, i32, i32, i32, i32, Option<u32>),
    Pointer(
        String,
        String,
        Option<f32>,
        Option<f32>,
        Option<i32>,
        Option<i32>,
    ),
    Trackpad(String, bool),
    Button(String, String),
    Launch(String, String),
    LaunchTerminate(String, String),
    Install(String, String),
    SetSiri(String, bool),
    LeanProfile(String),
    Freeze(String),
    Thaw(String),
    OpenUrl(String, String),
    Biometric(String, String),
    Rotate(String, String),
    Orientation(String, Option<String>),
    Fidelity(String, Option<String>),
    FoldPosture(String, String),
    FoldAngle(String, i32),
    Crown(String, i32),
    Gesture(String, String),
    Pair(String, String),
    Unpair(String),
    Pairs,
    PairsActivate(String),
    PairsTogether(String, bool),
    Benchmark(String),
    AotStatus,
    RuntimeList,
    StatusText,
    DevStatusText,
    DuoStatusText,
    SetupXcode(String),
    GpuSet(String, String),
    Presets,
    Models(String),
    Gpus,
    HostInfo,
    Console(Vec<String>),
}

#[derive(Debug)]
pub enum CliEvent {
    Devices(Vec<DeviceInfo>),
    Presets(Vec<PresetInfo>),
    Models(Vec<ModelInfo>),
    Gpus(Vec<GpuInfo>),
    Snapshot(String, Snapshot),
    FramePng(Vec<u8>),
    ConsoleOutput(String, String),
    Pairs(Vec<PairInfo>),
    Log(String),
    Done,
}

fn log(ev: &Sender<CliEvent>, msg: String) {
    let _ = ev.send(CliEvent::Log(redact_tokens(&msg)));
}

fn short(text: &str) -> String {
    let t = redact_tokens(text.trim());
    if t.len() > 240 {
        format!("{}...", &t[..240])
    } else {
        t
    }
}

fn host_info(backend: &SimboxBackend) -> String {
    let mut out = String::new();
    match backend.console(&[
        "native".into(),
        "serve".into(),
        "status".into(),
        "--json".into(),
    ]) {
        Ok(text) => {
            if let Ok(doc) = serde_json::from_str::<serde_json::Value>(&text) {
                if let Some(s) = doc.get("output").and_then(|v| v.as_str()) {
                    out.push_str(&redact_tokens(s));
                    out.push('\n');
                }
            }
        }
        Err(e) => out.push_str(&format!("serve status: {e}\n")),
    }
    if let Ok(mem) = std::fs::read_to_string("/proc/meminfo") {
        for line in mem.lines() {
            if line.starts_with("MemAvailable") || line.starts_with("MemTotal") {
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    out
}

pub fn spawn(
    rx: Receiver<CliAction>,
    ev: Sender<CliEvent>,
    wake: Arc<dyn Fn() + Send + Sync>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let backend = SimboxBackend;
        while let Ok(action) = rx.recv() {
            match action {
                CliAction::Devices => match backend.list_devices() {
                    Ok(devices) => {
                        let _ = ev.send(CliEvent::Devices(devices));
                    }
                    Err(e) => log(&ev, e),
                },
                CliAction::Presets => match backend.presets() {
                    Ok(v) => {
                        let _ = ev.send(CliEvent::Presets(v));
                    }
                    Err(e) => log(&ev, e),
                },
                CliAction::Models(platform) => match backend.models(&platform) {
                    Ok(v) => {
                        let _ = ev.send(CliEvent::Models(v));
                    }
                    Err(e) => log(&ev, e),
                },
                CliAction::Gpus => match backend.gpus() {
                    Ok(v) => {
                        let _ = ev.send(CliEvent::Gpus(v));
                    }
                    Err(e) => log(&ev, e),
                },
                CliAction::HostInfo => {
                    let info = host_info(&backend);
                    let _ = ev.send(CliEvent::ConsoleOutput("host".into(), info));
                }
                CliAction::Boot(name) => report(&backend.boot(&name), &ev, &format!("boot {name}")),
                CliAction::CreateAndBoot(name) => report(
                    &backend.create_and_boot(&name),
                    &ev,
                    &format!("create+boot {name}"),
                ),
                CliAction::CreateFull(name, preset, model, gpu) => report(
                    &backend.create_full(
                        &name,
                        preset.as_deref(),
                        model.as_deref(),
                        gpu.as_deref(),
                    ),
                    &ev,
                    &format!("create {name}"),
                ),
                CliAction::QuickEnter(name) => {
                    report(&backend.quick_enter(&name), &ev, &format!("enter {name}"))
                }
                CliAction::Stop(name) => report(&backend.stop(&name), &ev, &format!("stop {name}")),
                CliAction::Delete(name, stop_first) => report(
                    &backend.delete(&name, stop_first),
                    &ev,
                    &format!("delete {name}"),
                ),
                CliAction::ServeStart(phone) => {
                    report(&backend.serve_start(phone.as_deref()), &ev, "serve start")
                }
                CliAction::ServeStop => report(&backend.serve_stop(), &ev, "serve stop"),
                CliAction::ServeLink(control) => match backend.serve_link(control) {
                    Ok(out) => {
                        let _ = ev.send(CliEvent::ConsoleOutput(
                            "serve link".into(),
                            redact_tokens(&out),
                        ));
                    }
                    Err(e) => log(&ev, e),
                },
                CliAction::Snapshot(name) => match backend.snapshot(&name) {
                    Ok(snap) => {
                        let n = snap.elements.len();
                        let _ = ev.send(CliEvent::Snapshot(name, snap));
                        log(&ev, format!("snapshot: {n} elements"));
                    }
                    Err(e) => log(&ev, e),
                },
                CliAction::ScreenshotSave(name, dir_opt) => {
                    let dir = match dir_opt {
                        Some(d) if !d.is_empty() => PathBuf::from(d),
                        _ => home_dir().join("Pictures"),
                    };
                    let _ = std::fs::create_dir_all(&dir);
                    let ts = crate::arbiter::now_unix();
                    let out: PathBuf = dir.join(format!("simdrive-{ts}.png"));
                    match backend.screenshot(&name, &out, None) {
                        Ok(_) => log(&ev, format!("screenshot saved {}", out.display())),
                        Err(e) => log(&ev, e),
                    }
                }
                CliAction::ScreenshotFrame(name) => {
                    let path = crate::simbox::frame_temp_path();
                    match backend.screenshot(&name, &path, Some(2)) {
                        Ok(_) => match std::fs::read(&path) {
                            Ok(bytes) => {
                                let _ = ev.send(CliEvent::FramePng(bytes));
                            }
                            Err(e) => log(&ev, format!("read screenshot: {e}")),
                        },
                        Err(e) => log(&ev, e),
                    }
                }
                CliAction::TapTarget(name, target) => report(
                    &backend.tap_target(&name, &target),
                    &ev,
                    &format!("tap {target}"),
                ),
                CliAction::TapLong(name, target, ms) => report(
                    &backend.tap_long(&name, &target, ms),
                    &ev,
                    &format!("long-press {target}"),
                ),
                CliAction::TypeText(name, text, submit) => {
                    report(&backend.type_text(&name, &text, submit), &ev, "type")
                }
                CliAction::TypeFull(name, text, into, clear, submit, keys) => report(
                    &backend.type_full(&name, &text, into.as_deref(), clear, submit, keys),
                    &ev,
                    "type",
                ),
                CliAction::SwipeDir(name, dir) => report(
                    &backend.swipe_dir(&name, &dir),
                    &ev,
                    &format!("swipe {dir}"),
                ),
                CliAction::SwipeCoords(name, x1, y1, x2, y2, ms) => report(
                    &backend.swipe_coords(&name, x1, y1, x2, y2, ms),
                    &ev,
                    "swipe coords",
                ),
                CliAction::Pointer(name, act, nx, ny, dx, dy) => report(
                    &backend.pointer(&name, &act, nx, ny, dx, dy),
                    &ev,
                    &format!("pointer {act}"),
                ),
                CliAction::Trackpad(name, on) => {
                    report(&backend.trackpad(&name, on), &ev, "trackpad")
                }
                CliAction::Button(name, button) => report(
                    &backend.button(&name, &button),
                    &ev,
                    &format!("button {button}"),
                ),
                CliAction::Launch(name, bid) => {
                    report(&backend.launch(&name, &bid), &ev, &format!("launch {bid}"))
                }
                CliAction::LaunchTerminate(name, bid) => report(
                    &backend.launch_terminate(&name, &bid),
                    &ev,
                    &format!("launch (terminate) {bid}"),
                ),
                CliAction::Install(name, path) => {
                    let res = backend.install(&name, &path);
                    report(&res, &ev, &format!("install {path}"));
                    let text = match res {
                        Ok(out) => format!("Installed on {name}: {}", short(&out)),
                        Err(e) => format!("Install failed on {name}: {e}"),
                    };
                    let _ = ev.send(CliEvent::ConsoleOutput("install".into(), text));
                }
                CliAction::SetSiri(name, on) => {
                    let res = backend.set_siri(&name, on);
                    report(&res, &ev, if on { "siri on" } else { "siri off" });
                    let text = match res {
                        Ok(out) => {
                            format!("Siri {}: {}", if on { "on" } else { "off" }, short(&out))
                        }
                        Err(e) => format!("Siri {} failed: {e}", if on { "on" } else { "off" }),
                    };
                    let _ = ev.send(CliEvent::ConsoleOutput("siri".into(), text));
                }
                CliAction::LeanProfile(name) => {
                    let res = backend.lean_profile(&name);
                    report(&res, &ev, "lean profile");
                    let text = match res {
                        Ok(out) => format!("Lean profile applied: {}", short(&out)),
                        Err(e) => format!("Lean profile failed: {e}"),
                    };
                    let _ = ev.send(CliEvent::ConsoleOutput("lean".into(), text));
                }
                CliAction::Freeze(name) => report(&backend.freeze_device(&name), &ev, "freeze"),
                CliAction::Thaw(name) => report(&backend.thaw_device(&name), &ev, "thaw"),
                CliAction::OpenUrl(name, url) => {
                    report(&backend.open_url(&name, &url), &ev, "open-url")
                }
                CliAction::Biometric(name, act) => report(
                    &backend.biometric(&name, &act),
                    &ev,
                    &format!("biometric {act}"),
                ),
                CliAction::Rotate(name, dir) => {
                    report(&backend.rotate(&name, &dir), &ev, &format!("rotate {dir}"))
                }
                CliAction::Orientation(name, target) => report(
                    &backend.orientation(&name, target.as_deref()),
                    &ev,
                    "orientation",
                ),
                CliAction::Fidelity(name, level) => {
                    report(&backend.fidelity(&name, level.as_deref()), &ev, "fidelity")
                }
                CliAction::FoldPosture(name, posture) => report(
                    &backend.fold_posture(&name, &posture),
                    &ev,
                    &format!("fold {posture}"),
                ),
                CliAction::FoldAngle(name, angle) => report(
                    &backend.fold_angle(&name, angle),
                    &ev,
                    &format!("fold {angle}"),
                ),
                CliAction::Crown(name, delta) => {
                    report(&backend.crown(&name, delta), &ev, &format!("crown {delta}"))
                }
                CliAction::Gesture(name, kind) => report(
                    &backend.gesture(&name, &kind),
                    &ev,
                    &format!("gesture {kind}"),
                ),
                CliAction::Pair(watch, phone) => {
                    let res = backend.pair(&watch, &phone);
                    report(&res, &ev, "pair");
                    if res.is_ok() {
                        emit_pairs(&backend, &ev);
                    }
                }
                CliAction::Unpair(id) => {
                    let res = backend.unpair(&id);
                    report(&res, &ev, "unpair");
                    if res.is_ok() {
                        emit_pairs(&backend, &ev);
                    }
                }
                CliAction::Pairs => emit_pairs(&backend, &ev),
                CliAction::PairsActivate(id) => {
                    let res = backend.pairs_activate(&id);
                    report(&res, &ev, "pairs activate");
                    if res.is_ok() {
                        emit_pairs(&backend, &ev);
                    }
                }
                CliAction::PairsTogether(id, on) => {
                    let res = backend.pairs_together(&id, on);
                    report(
                        &res,
                        &ev,
                        &format!("pairs together {}", if on { "on" } else { "off" }),
                    );
                    if res.is_ok() {
                        emit_pairs(&backend, &ev);
                    }
                }
                CliAction::SetupXcode(path) => {
                    report(&backend.setup_xcode_xip(&path), &ev, "setup-xcode")
                }
                CliAction::GpuSet(device, selector) => {
                    report(&backend.gpu_set(&device, &selector), &ev, "gpu set")
                }
                CliAction::Benchmark(name) => console_out(
                    &backend,
                    vec![
                        "native".into(),
                        "benchmark".into(),
                        name.clone(),
                        "--json".into(),
                    ],
                    &format!("benchmark {name}"),
                    &ev,
                ),
                CliAction::AotStatus => console_out(
                    &backend,
                    vec![
                        "native".into(),
                        "aot".into(),
                        "status".into(),
                        "--json".into(),
                    ],
                    "aot status",
                    &ev,
                ),
                CliAction::RuntimeList => console_out(
                    &backend,
                    vec![
                        "native".into(),
                        "runtime".into(),
                        "list".into(),
                        "--json".into(),
                    ],
                    "runtimes",
                    &ev,
                ),
                CliAction::StatusText => console_out(
                    &backend,
                    vec!["native".into(), "status".into()],
                    "host status",
                    &ev,
                ),
                CliAction::DevStatusText => console_out(
                    &backend,
                    vec!["native".into(), "dev-status".into()],
                    "dev status",
                    &ev,
                ),
                CliAction::DuoStatusText => console_out(
                    &backend,
                    vec!["native".into(), "duo-status".into()],
                    "duo status",
                    &ev,
                ),
                CliAction::Console(args) => {
                    let title = format!("simbox {}", args.join(" "));
                    console_out(&backend, args, &title, &ev);
                }
            }
            let _ = ev.send(CliEvent::Done);
            (wake)();
        }
    })
}

fn console_out(backend: &SimboxBackend, args: Vec<String>, title: &str, ev: &Sender<CliEvent>) {
    match backend.console(&args) {
        Ok(out) => {
            let text = redact_tokens(&out);
            let capped: String = text.chars().take(100_000).collect();
            let _ = ev.send(CliEvent::ConsoleOutput(title.to_string(), capped));
        }
        Err(e) => log(ev, format!("{title}: {e}")),
    }
}

fn report(result: &Result<String, String>, ev: &Sender<CliEvent>, what: &str) {
    match result {
        Ok(out) => log(ev, format!("{what}: {}", short(out))),
        Err(e) => log(ev, format!("{what}: {e}")),
    }
}

/// Fetch the pair list and publish both the structured event and the raw
/// console text (the console keeps the CLI view for debugging).
fn emit_pairs(backend: &SimboxBackend, ev: &Sender<CliEvent>) {
    match backend.pairs() {
        Ok(out) => {
            match parse_pairs(&out) {
                Ok(pairs) => {
                    let _ = ev.send(CliEvent::Pairs(pairs));
                }
                Err(e) => log(ev, e),
            }
            let _ = ev.send(CliEvent::ConsoleOutput("pairs".into(), redact_tokens(&out)));
        }
        Err(e) => log(ev, e),
    }
}
