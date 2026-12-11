//! CLI worker thread: runs simbox actions off the UI thread and reports
//! results back as events. Sequential by design — one simbox call at a time.

use crate::simbox::{home_dir, DeviceBackend, DeviceInfo, SimboxBackend, Snapshot};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};

#[derive(Debug, Clone)]
pub enum CliAction {
    Devices,
    Boot(String),
    CreateAndBoot(String),
    Stop(String),
    ServeStart(Option<String>),
    Snapshot(String),
    ScreenshotSave(String),
    /// Polling-fallback frame: screenshot scaled down, bytes returned.
    ScreenshotFrame(String),
    TapTarget(String, String),
    #[allow(dead_code)]
    TypeText(String, String, bool),
    SwipeDir(String, String),
    Button(String, String),
    Launch(String, String),
    OpenUrl(String, String),
    Biometric(String, String),
    Rotate(String, String),
}

#[derive(Debug)]
pub enum CliEvent {
    Devices(Vec<DeviceInfo>),
    Snapshot(String, Snapshot),
    FramePng(Vec<u8>),
    Log(String),
    Done,
}

fn log(ev: &Sender<CliEvent>, msg: String) {
    let _ = ev.send(CliEvent::Log(msg));
}

fn short(text: &str) -> String {
    let t = text.trim();
    if t.len() > 240 {
        format!("{}...", &t[..240])
    } else {
        t.to_string()
    }
}

pub fn spawn(
    rx: Receiver<CliAction>,
    ev: Sender<CliEvent>,
    wake: egui::Context,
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
                CliAction::Boot(name) => report(&backend.boot(&name), &ev, &format!("boot {name}")),
                CliAction::CreateAndBoot(name) => report(
                    &backend.create_and_boot(&name),
                    &ev,
                    &format!("create+boot {name}"),
                ),
                CliAction::Stop(name) => report(&backend.stop(&name), &ev, &format!("stop {name}")),
                CliAction::ServeStart(phone) => {
                    report(&backend.serve_start(phone.as_deref()), &ev, "serve start")
                }
                CliAction::Snapshot(name) => match backend.snapshot(&name) {
                    Ok(snap) => {
                        let n = snap.elements.len();
                        let _ = ev.send(CliEvent::Snapshot(name, snap));
                        log(&ev, format!("snapshot: {n} elements"));
                    }
                    Err(e) => log(&ev, e),
                },
                CliAction::ScreenshotSave(name) => {
                    let dir = home_dir().join("Pictures");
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
                CliAction::TypeText(name, text, submit) => {
                    report(&backend.type_text(&name, &text, submit), &ev, "type")
                }
                CliAction::SwipeDir(name, dir) => report(
                    &backend.swipe_dir(&name, &dir),
                    &ev,
                    &format!("swipe {dir}"),
                ),
                CliAction::Button(name, button) => report(
                    &backend.button(&name, &button),
                    &ev,
                    &format!("button {button}"),
                ),
                CliAction::Launch(name, bid) => {
                    report(&backend.launch(&name, &bid), &ev, &format!("launch {bid}"))
                }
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
            }
            let _ = ev.send(CliEvent::Done);
            wake.request_repaint();
        }
    })
}

fn report(result: &Result<String, String>, ev: &Sender<CliEvent>, what: &str) {
    match result {
        Ok(out) => log(ev, format!("{what}: {}", short(out))),
        Err(e) => log(ev, format!("{what}: {e}")),
    }
}
