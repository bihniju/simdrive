//! egui application: device canvas, co-drive takeover, agent-controls panel.

use egui::{Align2, Color32, Context, FontId, Pos2, Rect, Vec2};
use simdrive_core::arbiter::{self, Mode};
use simdrive_core::config::Config;
use simdrive_core::simbox::{AxElement, DeviceInfo, GpuInfo, ModelInfo, PresetInfo};
use simdrive_core::stream::{FrameSlot, LiveCmd, StreamEvent, StreamParams};
use simdrive_core::worker::{CliAction, CliEvent};
use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

const TEX_OPTS: egui::TextureOptions = egui::TextureOptions {
    magnification: egui::TextureFilter::Linear,
    minification: egui::TextureFilter::Linear,
    wrap_mode: egui::TextureWrapMode::ClampToEdge,
    mipmap_mode: None,
};

/// Fit an aspect box centred inside avail.
pub fn fit_rect(avail: Rect, frame_w: f32, frame_h: f32) -> Rect {
    let (fw, fh) = (frame_w.max(1.0), frame_h.max(1.0));
    let scale = (avail.width() / fw).min(avail.height() / fh);
    let size = Vec2::new(fw * scale, fh * scale);
    let min = avail.center() - size / 2.0;
    Rect::from_min_size(min, size)
}

/// Window position -> normalised device coordinates (clamped 0..1).
pub fn norm_pos(rect: Rect, pos: Pos2) -> (f32, f32) {
    let x = ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
    let y = ((pos.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
    (x, y)
}

/// egui Key -> HID usage id (US layout), matching the serve web UI map.
pub fn key_to_hid(key: egui::Key) -> Option<u32> {
    use egui::Key::*;
    Some(match key {
        Enter => 0x28,
        Escape => 0x29,
        Backspace => 0x2a,
        Tab => 0x2b,
        Space => 0x2c,
        Minus => 0x2d,
        Equals => 0x2e,
        ArrowRight => 0x4f,
        ArrowLeft => 0x50,
        ArrowUp => 0x52,
        ArrowDown => 0x51,
        Home => 0x4a,
        PageUp => 0x4b,
        Delete => 0x4c,
        PageDown => 0x4e,
        _ => return None,
    })
}

struct Ghost {
    x: f32,
    y: f32,
    at: Instant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Home,
    Viewer,
}

struct Toast {
    msg: String,
    at: Instant,
    error: bool,
}

pub struct SimApp {
    page: Page,
    config: Config,
    mode: Mode,
    devices: Vec<DeviceInfo>,
    presets: Vec<PresetInfo>,
    models: Vec<ModelInfo>,
    gpus: Vec<GpuInfo>,
    selected: Option<String>,
    new_name: String,
    quick_enter: String,
    create_preset: Option<String>,
    create_model: Option<String>,
    create_gpu: Option<String>,
    model_search: String,
    models_requested: bool,
    confirm_delete: Option<String>,
    next_devices_at: Instant,
    host_info: String,

    texture: Option<egui::TextureHandle>,
    frame_size: [u32; 2],
    last_frame_at: Option<Instant>,
    fallback_active: bool,
    next_poll_at: Instant,
    fps: f32,
    frames_count: u32,
    fps_at: Instant,

    cmd_tx: Sender<LiveCmd>,
    cli_tx: Sender<CliAction>,
    frame_slot: FrameSlot,
    stream_ev_rx: Receiver<StreamEvent>,
    cli_ev_rx: Receiver<CliEvent>,

    logs: VecDeque<String>,
    stream_status: String,
    hello_model: Option<String>,

    ax_elements: Vec<AxElement>,
    ax_screen: Option<[f32; 2]>,
    ax_front: Vec<String>,

    type_text: String,
    bundle_id: String,
    url_text: String,

    busy: bool,
    kbd_capture: bool,
    pointer_capture: bool,
    last_touch_sent: Instant,
    last_touch_pos: (f32, f32),
    ghost: Option<Ghost>,
    ax_overlay: bool,
    ax_search: String,
    install_path: String,
    pair_watch: String,
    pair_phone: String,
    unpair_id: String,
    crown_delta: String,
    fold_angle: i32,
    type_into: String,
    type_clear: bool,
    type_keys: bool,
    console_cmd: String,
    console_output: String,
    xcode_xip: String,
    toasts: VecDeque<Toast>,
    set_width: u32,
    set_fps: u32,
    set_theme: String,
    set_serve_host: String,
    set_serve_token: String,
    set_screenshot_dir: String,
    set_attach: bool,
}

impl SimApp {
    pub fn new(
        ctx: Context,
        initial_device: Option<String>,
        config: Config,
        start_viewer: bool,
    ) -> Self {
        match config.theme.as_str() {
            "light" => ctx.set_visuals(egui::Visuals::light()),
            _ => ctx.set_visuals(egui::Visuals::dark()),
        }
        let (cmd_tx, cmd_rx) = std::sync::mpsc::channel::<LiveCmd>();
        let frame_slot = FrameSlot::new();
        let (sev_tx, sev_rx) = std::sync::mpsc::channel::<StreamEvent>();
        let _ = simdrive_core::stream::spawn(
            cmd_rx,
            frame_slot.clone(),
            sev_tx,
            initial_device.clone(),
            StreamParams {
                width: config.stream_width,
                fps: config.stream_fps,
                host: config.serve_host.clone(),
                token: config.serve_token.clone(),
                codec: simdrive_core::stream::StreamCodec::Jpeg,
            },
            {
                let c = ctx.clone();
                std::sync::Arc::new(move || c.request_repaint())
            },
        );
        let (cli_tx, cli_rx) = std::sync::mpsc::channel::<CliAction>();
        let (cev_tx, cev_rx) = std::sync::mpsc::channel::<CliEvent>();
        let _ = simdrive_core::worker::spawn(cli_rx, cev_tx, {
            let c = ctx.clone();
            std::sync::Arc::new(move || c.request_repaint())
        });

        let state = arbiter::load();
        let set_width = config.stream_width;
        let set_fps = config.stream_fps;
        let set_theme = config.theme.clone();
        let set_serve_host = config.serve_host.clone().unwrap_or_default();
        let set_serve_token = config.serve_token.clone().unwrap_or_default();
        let set_screenshot_dir = config.screenshot_dir.clone().unwrap_or_default();
        let set_attach = config.attach_on_start;
        let mut app = Self {
            page: if start_viewer {
                Page::Viewer
            } else {
                Page::Home
            },
            config,
            mode: state.mode,
            devices: Vec::new(),
            presets: Vec::new(),
            models: Vec::new(),
            gpus: Vec::new(),
            selected: initial_device.clone(),
            new_name: initial_device
                .clone()
                .unwrap_or_else(|| "iphone18pro".to_string()),
            quick_enter: initial_device.clone().unwrap_or_default(),
            create_preset: None,
            create_model: None,
            create_gpu: None,
            model_search: String::new(),
            models_requested: false,
            confirm_delete: None,
            next_devices_at: Instant::now(),
            host_info: String::new(),
            texture: None,
            frame_size: [528, 1146],
            last_frame_at: None,
            fallback_active: false,
            next_poll_at: Instant::now() + Duration::from_secs(8),
            fps: 0.0,
            frames_count: 0,
            fps_at: Instant::now(),
            cmd_tx,
            cli_tx,
            frame_slot,
            stream_ev_rx: sev_rx,
            cli_ev_rx: cev_rx,
            logs: VecDeque::new(),
            stream_status: "connecting...".to_string(),
            hello_model: None,
            ax_elements: Vec::new(),
            ax_screen: None,
            ax_front: Vec::new(),
            type_text: String::new(),
            bundle_id: String::new(),
            url_text: String::new(),
            busy: false,
            kbd_capture: false,
            pointer_capture: false,
            last_touch_sent: Instant::now() - Duration::from_secs(1),
            last_touch_pos: (0.5, 0.5),
            ghost: None,
            ax_overlay: false,
            ax_search: String::new(),
            install_path: String::new(),
            pair_watch: String::new(),
            pair_phone: String::new(),
            unpair_id: String::new(),
            crown_delta: "3".to_string(),
            fold_angle: 0,
            type_into: String::new(),
            type_clear: false,
            type_keys: false,
            console_cmd: String::new(),
            console_output: String::new(),
            xcode_xip: String::new(),
            toasts: VecDeque::new(),
            set_width,
            set_fps,
            set_theme,
            set_serve_host,
            set_serve_token,
            set_screenshot_dir,
            set_attach,
        };
        app.log("simdrive starting; discovering devices...".into());
        if app.mode == Mode::Human {
            app.log("resumed in HUMAN mode (agent paused). Press Release when done.".into());
        }
        app.send_cli(CliAction::Devices);
        app.send_cli(CliAction::Presets);
        app.send_cli(CliAction::Gpus);
        app.send_cli(CliAction::HostInfo);
        app
    }

    fn log(&mut self, msg: String) {
        let is_error = msg.to_lowercase().contains("failed") || msg.contains("disconnected");
        if is_error {
            self.toasts.push_back(Toast {
                msg: msg.clone(),
                at: Instant::now(),
                error: true,
            });
            while self.toasts.len() > 4 {
                self.toasts.pop_front();
            }
        }
        Self::append_log_file(&msg);
        self.logs.push_back(msg);
        while self.logs.len() > 200 {
            self.logs.pop_front();
        }
    }

    fn append_log_file(msg: &str) {
        use std::io::Write as _;
        let dir = simdrive_core::simbox::home_dir().join(".local/share/simdrive");
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("simdrive.log"))
        {
            let _ = writeln!(f, "[{}] {msg}", arbiter::now_unix());
        }
    }

    fn send_cli(&mut self, action: CliAction) {
        self.busy = true;
        if self.cli_tx.send(action).is_err() {
            self.log("worker thread died".into());
        }
    }

    fn takeover(&mut self, why: &str) {
        if self.mode == Mode::Agent {
            self.mode = Mode::Human;
            let _ = arbiter::save(Mode::Human, self.selected.as_deref());
            self.log(format!(
                "YOU ARE DRIVING ({why}); agent paused. Release to hand back."
            ));
        }
    }

    fn release(&mut self) {
        self.mode = Mode::Agent;
        let _ = arbiter::save(Mode::Agent, self.selected.as_deref());
        self.log("released: agent may drive again ('simdrive check' now exits 0)".into());
    }

    /// Any human-originated control action takes over first.
    fn human_gate(&mut self, why: &str) {
        self.takeover(why);
    }

    fn set_device(&mut self, name: String, announce: bool) {
        if self.selected.as_deref() == Some(name.as_str()) {
            return;
        }
        self.selected = Some(name.clone());
        self.new_name = name.clone();
        self.quick_enter = name.clone();
        self.ax_elements.clear();
        self.fallback_active = false;
        self.config.last_device = Some(name.clone());
        let _ = simdrive_core::config::save(&self.config);
        let _ = self.cmd_tx.send(LiveCmd::SetDevice(name.clone()));
        let _ = arbiter::save(self.mode, Some(&name));
        if announce {
            self.log(format!("attaching to {name}"));
        }
    }

    fn selected_name(&self) -> Option<String> {
        self.selected.clone()
    }

    fn set_frame(&mut self, ctx: &Context, w: u32, h: u32, rgba: &[u8]) {
        if w == 0 || h == 0 || rgba.len() < (w * h * 4) as usize {
            return;
        }
        let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba);
        match &mut self.texture {
            Some(tex) => tex.set(img, TEX_OPTS),
            None => {
                self.texture = Some(ctx.load_texture("screen", img, TEX_OPTS));
            }
        }
        self.frame_size = [w, h];
        self.last_frame_at = Some(Instant::now());
        self.frames_count += 1;
    }

    fn enter_device(&mut self, name: &str, state: &str) {
        self.set_device(name.to_string(), true);
        let s = state.to_lowercase();
        if s.contains("stop") || s.contains("off") || s.contains("shutdown") || s == "created" {
            self.send_cli(CliAction::QuickEnter(name.to_string()));
        }
        self.page = Page::Viewer;
    }

    #[allow(deprecated)]
    fn show_toasts(&mut self, ctx: &Context) {
        if self.toasts.is_empty() {
            return;
        }
        let items: Vec<(String, bool)> = self
            .toasts
            .iter()
            .map(|t| (t.msg.clone(), t.error))
            .collect();
        egui::Area::new(egui::Id::new("simdrive-toasts"))
            .anchor(egui::Align2::LEFT_BOTTOM, egui::Vec2::new(10.0, -10.0))
            .show(ctx, |ui| {
                for (msg, error) in &items {
                    let color = if *error {
                        Color32::from_rgb(200, 70, 60)
                    } else {
                        Color32::from_rgb(70, 140, 200)
                    };
                    ui.label(
                        egui::RichText::new(msg)
                            .background_color(color)
                            .color(Color32::WHITE),
                    );
                }
            });
        ctx.request_repaint_after(Duration::from_secs(1));
    }

    fn home_ui(&mut self, ui: &mut egui::Ui) {
        if !self.models_requested {
            self.models_requested = true;
            self.send_cli(CliAction::Models("ios".to_string()));
        }
        // Delete confirmation modal
        if let Some(name) = self.confirm_delete.clone() {
            let mut keep_open = true;
            egui::Window::new("Delete device?")
                .collapsible(false)
                .show(ui.ctx(), |ui| {
                    ui.label(format!(
                        "Delete device '{name}' from simbox? This cannot be undone."
                    ));
                    ui.horizontal(|ui| {
                        if ui.button("Delete").clicked() {
                            self.send_cli(CliAction::Delete(name.clone(), true));
                            self.confirm_delete = None;
                            self.next_devices_at = Instant::now();
                            keep_open = false;
                        }
                        if ui.button("Cancel").clicked() {
                            self.confirm_delete = None;
                            keep_open = false;
                        }
                    });
                });
            let _ = keep_open;
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Devices");
            if self.devices.is_empty() {
                ui.label("No devices found. Create one below, or check Host status.");
            }
            let devices = self.devices.clone();
            for d in &devices {
                ui.horizontal(|ui| {
                    let color = if d.state.contains("run") || d.state == "starting" {
                        Color32::from_rgb(80, 200, 120)
                    } else {
                        Color32::from_rgb(160, 160, 160)
                    };
                    ui.label(egui::RichText::new(format!("[{}]", d.state)).color(color));
                    ui.label(egui::RichText::new(&d.name).strong());
                    ui.label(format!("{} · {} · {}", d.model, d.os, d.id));
                    if ui.button("Enter").clicked() {
                        self.enter_device(&d.name.clone(), &d.state.clone());
                    }
                    if ui.button("Boot").clicked() {
                        self.send_cli(CliAction::Boot(d.name.clone()));
                        self.next_devices_at = Instant::now();
                    }
                    if ui.button("Stop").clicked() {
                        self.send_cli(CliAction::Stop(d.name.clone()));
                        self.next_devices_at = Instant::now();
                    }
                    if ui.button("Delete").clicked() {
                        self.confirm_delete = Some(d.name.clone());
                    }
                });
            }
            ui.horizontal(|ui| {
                ui.label("Quick enter (name or preset):");
                ui.add(
                    egui::TextEdit::singleline(&mut self.quick_enter)
                        .hint_text("iphone18pro")
                        .desired_width(180.0),
                );
                if ui.button("Enter").clicked() {
                    let name = self.quick_enter.trim().to_string();
                    if !name.is_empty() {
                        self.set_device(name.clone(), true);
                        self.send_cli(CliAction::QuickEnter(name));
                        self.page = Page::Viewer;
                    }
                }
            });
            ui.separator();
            ui.heading("Create device");
            ui.horizontal(|ui| {
                ui.label("name");
                ui.add(egui::TextEdit::singleline(&mut self.new_name).desired_width(160.0));
            });
            ui.horizontal(|ui| {
                ui.label("preset");
                let mut wanted = self.create_preset.clone();
                egui::ComboBox::from_id_salt("create-preset")
                    .selected_text(wanted.clone().unwrap_or_else(|| "none".to_string()))
                    .show_ui(ui, |ui| {
                        if ui.selectable_label(wanted.is_none(), "none").clicked() {
                            wanted = None;
                        }
                        for p in &self.presets {
                            let duo = if p.dual_display { " Duo" } else { "" };
                            let label = format!(
                                "{} - {} [{} {}{}]",
                                p.alias, p.model, p.platform, p.resolution, duo
                            );
                            if ui
                                .selectable_label(wanted.as_deref() == Some(&p.alias), label)
                                .clicked()
                            {
                                wanted = Some(p.alias.clone());
                            }
                        }
                    });
                self.create_preset = wanted;
            });
            ui.horizontal(|ui| {
                ui.label("model");
                ui.add(
                    egui::TextEdit::singleline(&mut self.model_search)
                        .hint_text("search models...")
                        .desired_width(150.0),
                );
                let mut wanted = self.create_model.clone();
                egui::ComboBox::from_id_salt("create-model")
                    .selected_text(wanted.clone().unwrap_or_else(|| "none".to_string()))
                    .show_ui(ui, |ui| {
                        if ui.selectable_label(wanted.is_none(), "none").clicked() {
                            wanted = None;
                        }
                        let q = self.model_search.to_lowercase();
                        for m in &self.models {
                            if !q.is_empty() && !m.name.to_lowercase().contains(&q) {
                                continue;
                            }
                            let label = format!(
                                "{} ({}) {} {}",
                                m.name, m.identifier, m.platform, m.resolution
                            );
                            if ui
                                .selectable_label(wanted.as_deref() == Some(&m.name), label)
                                .clicked()
                            {
                                wanted = Some(m.name.clone());
                            }
                        }
                    });
                self.create_model = wanted;
            });
            ui.horizontal(|ui| {
                ui.label("gpu");
                let mut wanted = self.create_gpu.clone();
                egui::ComboBox::from_id_salt("create-gpu")
                    .selected_text(wanted.clone().unwrap_or_else(|| "auto".to_string()))
                    .show_ui(ui, |ui| {
                        for sel in ["auto", "cpu", "intel", "amd", "nvidia"] {
                            if ui
                                .selectable_label(wanted.as_deref() == Some(sel), sel)
                                .clicked()
                            {
                                wanted = Some(sel.to_string());
                            }
                        }
                        for g in &self.gpus {
                            let label = format!("{} ({}, {})", g.name, g.vendor, g.gpu_type);
                            if ui
                                .selectable_label(wanted.as_deref() == Some(&g.vendor), label)
                                .clicked()
                            {
                                wanted = Some(g.vendor.clone());
                            }
                        }
                    });
                self.create_gpu = wanted;
            });
            if ui.button("Create + Boot").clicked() {
                let name = self.new_name.trim().to_string();
                if !name.is_empty() {
                    self.send_cli(CliAction::CreateFull(
                        name,
                        self.create_preset.clone(),
                        self.create_model.clone(),
                        self.create_gpu.clone(),
                    ));
                    self.next_devices_at = Instant::now();
                }
            }
            ui.separator();
            ui.heading("Host");
            if self.host_info.is_empty() {
                ui.label("host info not loaded yet...");
            } else {
                ui.label(egui::RichText::new(&self.host_info).monospace().small());
            }
            ui.horizontal(|ui| {
                if ui.button("Refresh host").clicked() {
                    self.send_cli(CliAction::HostInfo);
                }
                if ui.button("Status").clicked() {
                    self.send_cli(CliAction::StatusText);
                }
                if ui.button("Dev status").clicked() {
                    self.send_cli(CliAction::DevStatusText);
                }
                if ui.button("Serve start").clicked() {
                    let sel = self.selected_name();
                    self.send_cli(CliAction::ServeStart(sel));
                }
                if ui.button("Serve stop").clicked() {
                    self.send_cli(CliAction::ServeStop);
                }
                if ui.button("Serve link (control)").clicked() {
                    self.send_cli(CliAction::ServeLink(true));
                }
            });
            ui.separator();
            ui.heading("Settings");
            ui.horizontal(|ui| {
                ui.label("stream width");
                for w in [540u32, 900, 1400] {
                    ui.selectable_value(&mut self.set_width, w, w.to_string());
                }
                ui.label("fps");
                for f in [10u32, 20, 30] {
                    ui.selectable_value(&mut self.set_fps, f, f.to_string());
                }
            });
            ui.horizontal(|ui| {
                ui.label("theme");
                ui.selectable_value(&mut self.set_theme, "dark".to_string(), "dark");
                ui.selectable_value(&mut self.set_theme, "light".to_string(), "light");
                ui.checkbox(&mut self.set_attach, "attach last device on start");
            });
            ui.horizontal(|ui| {
                ui.label("screenshot dir");
                ui.add(
                    egui::TextEdit::singleline(&mut self.set_screenshot_dir).desired_width(260.0),
                );
            });
            ui.horizontal(|ui| {
                ui.label("remote serve host");
                ui.add(
                    egui::TextEdit::singleline(&mut self.set_serve_host)
                        .hint_text("127.0.0.1:8080 (optional)")
                        .desired_width(170.0),
                );
                ui.label("token");
                ui.add(
                    egui::TextEdit::singleline(&mut self.set_serve_token)
                        .password(true)
                        .desired_width(150.0),
                );
            });
            if ui.button("Save settings").clicked() {
                self.config.stream_width = self.set_width;
                self.config.stream_fps = self.set_fps;
                self.config.theme = self.set_theme.clone();
                self.config.attach_on_start = self.set_attach;
                self.config.screenshot_dir = if self.set_screenshot_dir.is_empty() {
                    None
                } else {
                    Some(self.set_screenshot_dir.clone())
                };
                self.config.serve_host = if self.set_serve_host.is_empty() {
                    None
                } else {
                    Some(self.set_serve_host.clone())
                };
                self.config.serve_token = if self.set_serve_token.is_empty() {
                    None
                } else {
                    Some(self.set_serve_token.clone())
                };
                match simdrive_core::config::save(&self.config) {
                    Ok(p) => self.log(format!("settings saved to {}", p.display())),
                    Err(e) => self.log(format!("save settings failed: {e}")),
                }
                match self.config.theme.as_str() {
                    "light" => ui.ctx().set_visuals(egui::Visuals::light()),
                    _ => ui.ctx().set_visuals(egui::Visuals::dark()),
                }
                let _ = self.cmd_tx.send(LiveCmd::SetParams(StreamParams {
                    width: self.config.stream_width,
                    fps: self.config.stream_fps,
                    host: self.config.serve_host.clone(),
                    token: self.config.serve_token.clone(),
                    codec: simdrive_core::stream::StreamCodec::Jpeg,
                }));
            }
            ui.separator();
            ui.heading("Console output");
            egui::ScrollArea::vertical()
                .id_salt("home-console")
                .max_height(180.0)
                .show(ui, |ui| {
                    if self.console_output.is_empty() {
                        ui.label("command output appears here");
                    } else {
                        ui.label(
                            egui::RichText::new(&self.console_output)
                                .monospace()
                                .small(),
                        );
                    }
                });
            ui.separator();
            ui.heading("Log");
            egui::ScrollArea::vertical()
                .id_salt("home-log")
                .max_height(150.0)
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    for line in &self.logs {
                        ui.label(egui::RichText::new(line).monospace().small());
                    }
                });
        });
    }

    fn poll_channels(&mut self, ctx: &Context) {
        self.toasts
            .retain(|t| t.at.elapsed() < Duration::from_secs(6));
        if let Some(f) = self.frame_slot.take() {
            self.fallback_active = false;
            self.set_frame(ctx, f.w, f.h, &f.rgba);
        }
        while let Ok(ev) = self.stream_ev_rx.try_recv() {
            match ev {
                StreamEvent::Log(m) => self.log(m),
                StreamEvent::Hello(v) => {
                    if let Some(m) = v.get("model").and_then(|x| x.as_str()) {
                        self.hello_model = Some(m.to_string());
                    }
                    self.log(format!(
                        "hello: {} ({})",
                        v.get("model").and_then(|x| x.as_str()).unwrap_or("?"),
                        v.get("platform").and_then(|x| x.as_str()).unwrap_or("?")
                    ));
                }
                StreamEvent::State(v) => {
                    let running = v.get("running").and_then(|x| x.as_bool()).unwrap_or(false);
                    let s = format!("device running={running}");
                    if self.stream_status != s {
                        self.stream_status = s;
                    }
                }
                StreamEvent::Connected => {
                    self.stream_status = "connected".to_string();
                    self.log("stream connected".into());
                }
                StreamEvent::Disconnected(m) => {
                    self.stream_status = format!("disconnected: {m}");
                    self.log(format!("disconnected: {m}"));
                }
            }
        }
        while let Ok(ev) = self.cli_ev_rx.try_recv() {
            match ev {
                CliEvent::Devices(list) => {
                    let need_pick = self.selected.is_none() && !list.is_empty();
                    self.devices = list;
                    if need_pick {
                        if let Some(d) = self.devices.first() {
                            let name = d.name.clone();
                            self.set_device(name, true);
                        }
                    }
                }
                CliEvent::Snapshot(name, snap) => {
                    if self.selected.as_deref() == Some(name.as_str()) {
                        self.ax_screen = snap.screen;
                        self.ax_front = snap.front.unwrap_or_default();
                        self.ax_elements = snap.elements;
                    }
                }
                CliEvent::FramePng(bytes) => {
                    if let Ok(img) = image::load_from_memory(&bytes) {
                        let rgba = img.to_rgba8();
                        let (w, h) = (rgba.width(), rgba.height());
                        self.fallback_active = true;
                        self.set_frame(ctx, w, h, rgba.as_raw());
                    }
                }
                CliEvent::Presets(v) => self.presets = v,
                CliEvent::Models(v) => self.models = v,
                CliEvent::Gpus(v) => self.gpus = v,
                CliEvent::Pairs(_) => {}
                CliEvent::ConsoleOutput(title, text) => {
                    if title == "host" {
                        self.host_info = text;
                    } else {
                        self.console_output = format!("== {title} ==\n{text}");
                        self.log(format!("{title}: done (see console output)"));
                    }
                }
                CliEvent::Log(m) => self.log(m),
                CliEvent::Done => self.busy = false,
            }
        }
        let elapsed = self.fps_at.elapsed();
        if elapsed >= Duration::from_secs(1) {
            self.fps = self.frames_count as f32 / elapsed.as_secs_f32();
            self.frames_count = 0;
            self.fps_at = Instant::now();
        }
        // Screenshot-polling fallback when the WS stream is silent.
        let silent = match self.last_frame_at {
            None => true,
            Some(t) => t.elapsed() > Duration::from_secs(8),
        };
        if silent && self.page == Page::Viewer && !self.busy && Instant::now() >= self.next_poll_at
        {
            if let Some(name) = self.selected_name() {
                self.send_cli(CliAction::ScreenshotFrame(name));
            }
            self.next_poll_at = Instant::now() + Duration::from_secs(5);
        }
        // Home-screen live device list (polls only while home is visible).
        if self.page == Page::Home && !self.busy && Instant::now() >= self.next_devices_at {
            self.send_cli(CliAction::Devices);
            self.next_devices_at = Instant::now() + Duration::from_secs(3);
        }
    }

    fn send_live(&self, cmd: LiveCmd) {
        let _ = self.cmd_tx.send(cmd);
    }
}

impl eframe::App for SimApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_channels(&ctx);
        // Keyboard shortcuts (not while typing in a text field).
        {
            let (ctrl, num1, num2, f5) = ui.input(|i| {
                (
                    i.modifiers.ctrl,
                    i.key_pressed(egui::Key::Num1),
                    i.key_pressed(egui::Key::Num2),
                    i.key_pressed(egui::Key::F5),
                )
            });
            if ctrl && num1 {
                self.page = Page::Home;
            } else if ctrl && num2 {
                self.page = Page::Viewer;
            } else if f5 && self.page == Page::Viewer {
                if let Some(sel) = self.selected_name() {
                    self.send_cli(CliAction::Snapshot(sel));
                }
            }
        }
        // Drag-and-drop an app bundle onto the window -> install field.
        let dropped: Vec<std::path::PathBuf> = ui.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if let Some(p) = dropped.first() {
            self.install_path = p.to_string_lossy().into_owned();
            self.page = Page::Viewer;
            self.log(format!("install file set: {}", self.install_path));
        }

        // ---- top bar ----
        egui::Panel::top("top").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("simdrive");
                ui.label("iOS simulator viewer + co-drive");
                ui.separator();
                if ui.button("Home").clicked() {
                    self.page = Page::Home;
                }
                if ui.button("Viewer").clicked() {
                    self.page = Page::Viewer;
                }
                ui.separator();
                let mut wanted: Option<String> = self.selected.clone();
                let label = self
                    .selected
                    .clone()
                    .unwrap_or_else(|| "no device".to_string());
                egui::ComboBox::from_id_salt("device")
                    .selected_text(label)
                    .show_ui(ui, |ui| {
                        for d in &self.devices {
                            let item_label = format!("{} ({}) [{}]", d.name, d.model, d.state);
                            ui.selectable_value(&mut wanted, Some(d.name.clone()), item_label);
                        }
                    });
                if wanted != self.selected {
                    if let Some(name) = wanted {
                        self.set_device(name, true);
                    }
                }
                if ui.button("Refresh").clicked() {
                    self.send_cli(CliAction::Devices);
                }
                ui.separator();
                let (txt, color) = match self.mode {
                    Mode::Agent => ("AGENT DRIVING", Color32::from_rgb(80, 200, 120)),
                    Mode::Human => ("YOU ARE DRIVING", Color32::from_rgb(255, 170, 60)),
                };
                ui.label(
                    egui::RichText::new(txt)
                        .strong()
                        .background_color(color)
                        .color(Color32::BLACK),
                );
                match self.mode {
                    Mode::Agent => {
                        if ui.button("Take over").clicked() {
                            self.takeover("top bar");
                        }
                    }
                    Mode::Human => {
                        if ui.button("Release to agent").clicked() {
                            self.release();
                        }
                    }
                }
                ui.separator();
                ui.label(format!(
                    "{:.0} fps · {}x{} · {}",
                    self.fps, self.frame_size[0], self.frame_size[1], self.stream_status
                ));
                if self.fallback_active {
                    ui.label(
                        egui::RichText::new("PNG polling (degraded)")
                            .background_color(Color32::from_rgb(255, 220, 90))
                            .color(Color32::BLACK),
                    );
                }
                if self.busy {
                    // No spinner widget: it forces a continuous repaint loop.
                    ui.label("busy...");
                }
            });
        });

        if self.page == Page::Home {
            egui::CentralPanel::default().show(ui, |ui| {
                self.home_ui(ui);
            });
            self.show_toasts(&ctx);
            return;
        }

        // ---- right panel: agent controls ----
        egui::Panel::right("panel")
            .default_size(340.0)
            .size_range(egui::Rangef::new(260.0, 560.0))
            .resizable(true)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.heading("Device");
                    if let Some(name) = self.selected.clone() {
                        if let Some(d) = self.devices.iter().find(|d| d.name == name) {
                            ui.label(format!(
                                "{} · {} · {} · [{}]",
                                d.name, d.model, d.os, d.state
                            ));
                        }
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.label("name");
                        ui.add(egui::TextEdit::singleline(&mut self.new_name).desired_width(120.0));
                    });
                    ui.horizontal_wrapped(|ui| {
                        let name = self.new_name.trim().to_string();
                        if !name.is_empty() && ui.button("Boot").clicked() {
                            self.set_device(name.clone(), true);
                            self.send_cli(CliAction::Boot(name.clone()));
                        }
                        if !name.is_empty() && ui.button("Create+Boot").clicked() {
                            self.set_device(name.clone(), true);
                            self.send_cli(CliAction::CreateAndBoot(name.clone()));
                        }
                        if let Some(sel) = self.selected_name() {
                            if ui.button("Stop").clicked() {
                                self.send_cli(CliAction::Stop(sel));
                            }
                        }
                    });
                    if ui.button("Start stream server (serve)").clicked() {
                        let sel = self.selected_name();
                        self.send_cli(CliAction::ServeStart(sel));
                    }
                    ui.separator();

                    ui.heading("View / AX");
                    ui.horizontal_wrapped(|ui| {
                        if let Some(sel) = self.selected_name() {
                            if ui.button("Snapshot").clicked() {
                                self.send_cli(CliAction::Snapshot(sel.clone()));
                            }
                            if ui.button("Screenshot (save)").clicked() {
                                self.send_cli(CliAction::ScreenshotSave(
                                    sel.clone(),
                                    self.config.screenshot_dir.clone(),
                                ));
                            }
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.checkbox(&mut self.ax_overlay, "overlay");
                        ui.add(egui::TextEdit::singleline(&mut self.ax_search).hint_text("filter elements...").desired_width(150.0));
                    });
                    if !self.ax_front.is_empty() {
                        ui.label(format!("front: {}", self.ax_front.join(", ")));
                    }
                    // AX elements (click = tap that target, takes over)
                    let elements: Vec<AxElement> = self.ax_elements.clone();
                    let screen = self.ax_screen;
                    egui::ScrollArea::vertical()
                        .id_salt("ax")
                        .max_height(220.0)
                        .show(ui, |ui| {
                            let q = self.ax_search.to_lowercase();
                            for el in &elements {
                                if !q.is_empty()
                                    && !el.display_label().to_lowercase().contains(&q)
                                {
                                    continue;
                                }
                                let resp = ui
                                    .button(el.display_label())
                                    .on_hover_text(format!("{:?} (right-click = long-press)", el.frame));
                                if resp.secondary_clicked() {
                                    if let Some(sel) = self.selected_name() {
                                        self.human_gate("AX long-press");
                                        self.send_cli(CliAction::TapLong(sel, el.ref_id.clone(), 600));
                                    }
                                }
                                if resp.clicked() {
                                    if let (Some(sel), Some((cx, cy)), Some([sw, sh])) =
                                        (self.selected_name(), el.center(), screen)
                                    {
                                        self.human_gate("AX tap");
                                        self.ghost = Some(Ghost {
                                            x: cx / sw.max(1.0),
                                            y: cy / sh.max(1.0),
                                            at: Instant::now(),
                                        });
                                        self.send_cli(CliAction::TapTarget(sel, el.ref_id.clone()));
                                    }
                                }
                            }
                            if elements.is_empty() {
                                ui.label("Snapshot to list accessibility elements.");
                            }
                        });
                    ui.separator();

                    ui.heading("Type");
                    let type_resp = ui.add(
                        egui::TextEdit::singleline(&mut self.type_text)
                            .hint_text("text for focused field...")
                            .desired_width(200.0),
                    );
                    if type_resp.has_focus() {
                        self.kbd_capture = false;
                    }
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Send").clicked() && !self.type_text.is_empty() {
                            self.human_gate("panel type");
                            self.send_live(LiveCmd::Text(self.type_text.clone()));
                            self.type_text.clear();
                        }
                        if ui.button("Send + Enter").clicked() && !self.type_text.is_empty() {
                            self.human_gate("panel type");
                            self.send_live(LiveCmd::Text(self.type_text.clone()));
                            self.send_live(LiveCmd::Key(0x28, true));
                            self.send_live(LiveCmd::Key(0x28, false));
                            self.type_text.clear();
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label("into");
                        ui.add(egui::TextEdit::singleline(&mut self.type_into).hint_text("@e5 optional").desired_width(80.0));
                        ui.checkbox(&mut self.type_clear, "clear");
                        ui.checkbox(&mut self.type_keys, "keys");
                    });
                    if ui.button("Type via CLI").clicked() && !self.type_text.is_empty() {
                        if let Some(sel) = self.selected_name() {
                            self.human_gate("panel type (cli)");
                            let into = if self.type_into.trim().is_empty() { None } else { Some(self.type_into.trim().to_string()) };
                            self.send_cli(CliAction::TypeFull(sel, self.type_text.clone(), into, self.type_clear, false, self.type_keys));
                            self.type_text.clear();
                        }
                    }
                    ui.separator();

                    ui.heading("Swipe / buttons");
                    if let Some(sel) = self.selected_name() {
                        ui.horizontal_wrapped(|ui| {
                            for dir in ["up", "down", "left", "right", "home", "back"] {
                                if ui.button(dir).clicked() {
                                    self.human_gate("panel swipe");
                                    self.send_cli(CliAction::SwipeDir(
                                        sel.clone(),
                                        dir.to_string(),
                                    ));
                                }
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            for b in ["home", "lock", "volup", "voldown", "side", "select", "menu", "tv", "playpause", "siri", "wallet", "back", "mute", "action"] {
                                if ui.button(b).clicked() {
                                    self.human_gate("panel button");
                                    self.send_cli(CliAction::Button(sel.clone(), b.to_string()));
                                }
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("swipe up (coords)").clicked() {
                                self.human_gate("panel swipe coords");
                                let (w, h) = (self.frame_size[0] as i32, self.frame_size[1] as i32);
                                self.send_cli(CliAction::SwipeCoords(sel.clone(), w / 2, h * 3 / 4, w / 2, h / 4, Some(300)));
                            }
                            if ui.button("swipe down (coords)").clicked() {
                                self.human_gate("panel swipe coords");
                                let (w, h) = (self.frame_size[0] as i32, self.frame_size[1] as i32);
                                self.send_cli(CliAction::SwipeCoords(sel.clone(), w / 2, h / 4, w / 2, h * 3 / 4, Some(300)));
                            }
                        });
                    }
                    ui.separator();

                    ui.heading("Launch / URL");
                    ui.horizontal_wrapped(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.bundle_id)
                                .hint_text("com.example.app")
                                .desired_width(180.0),
                        );
                        if let Some(sel) = self.selected_name() {
                            if ui.button("Launch").clicked() && !self.bundle_id.is_empty() {
                                self.human_gate("panel launch");
                                self.send_cli(CliAction::Launch(sel.clone(), self.bundle_id.clone()));
                            }
                            if ui.button("Restart").clicked() && !self.bundle_id.is_empty() {
                                self.human_gate("panel launch (terminate)");
                                self.send_cli(CliAction::LaunchTerminate(sel.clone(), self.bundle_id.clone()));
                            }
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.url_text)
                                .hint_text("https://... or app://deep-link")
                                .desired_width(180.0),
                        );
                        if let Some(sel) = self.selected_name() {
                            if ui.button("Open").clicked() && !self.url_text.is_empty() {
                                self.human_gate("panel open-url");
                                self.send_cli(CliAction::OpenUrl(sel, self.url_text.clone()));
                            }
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.install_path).hint_text("path to .app/.ipa (or drop file)").desired_width(200.0));
                        if let Some(sel) = self.selected_name() {
                            if ui.button("Install").clicked() && !self.install_path.is_empty() {
                                self.human_gate("panel install");
                                self.send_cli(CliAction::Install(sel, self.install_path.clone()));
                            }
                        }
                    });
                    ui.separator();

                    ui.heading("FaceID / rotate");
                    if let Some(sel) = self.selected_name() {
                        ui.horizontal_wrapped(|ui| {
                            for act in ["match", "nomatch", "enroll", "unenroll"] {
                                if ui.button(act).clicked() {
                                    self.human_gate("panel biometric");
                                    self.send_cli(CliAction::Biometric(
                                        sel.clone(),
                                        act.to_string(),
                                    ));
                                }
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            for dir in ["left", "right"] {
                                if ui.button(format!("rotate {dir}")).clicked() {
                                    self.human_gate("panel rotate");
                                    self.send_cli(CliAction::Rotate(sel.clone(), dir.to_string()));
                                }
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("orientation?").clicked() {
                                self.human_gate("panel orientation");
                                self.send_cli(CliAction::Orientation(sel.clone(), None));
                            }
                            for o in ["portrait", "landscapeLeft", "landscapeRight", "faceUp", "faceDown"] {
                                if ui.button(o).clicked() {
                                    self.human_gate("panel orientation");
                                    self.send_cli(CliAction::Orientation(sel.clone(), Some(o.to_string())));
                                }
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("fidelity?").clicked() {
                                self.human_gate("panel fidelity");
                                self.send_cli(CliAction::Fidelity(sel.clone(), None));
                            }
                            for lvl in ["fast", "high"] {
                                if ui.button(format!("fidelity {lvl}")).clicked() {
                                    self.human_gate("panel fidelity");
                                    self.send_cli(CliAction::Fidelity(sel.clone(), Some(lvl.to_string())));
                                }
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            let (nx, ny) = self.last_touch_pos;
                            if ui.button("ptr at").clicked() {
                                self.human_gate("panel pointer");
                                self.send_cli(CliAction::Pointer(sel.clone(), "at".into(), Some(nx), Some(ny), None, None));
                            }
                            if ui.button("ptr click").clicked() {
                                self.human_gate("panel pointer");
                                self.send_cli(CliAction::Pointer(sel.clone(), "click".into(), Some(nx), Some(ny), None, None));
                            }
                            if ui.button("ptr down").clicked() {
                                self.human_gate("panel pointer");
                                self.send_cli(CliAction::Pointer(sel.clone(), "down".into(), Some(nx), Some(ny), None, None));
                            }
                            if ui.button("ptr up").clicked() {
                                self.human_gate("panel pointer");
                                self.send_cli(CliAction::Pointer(sel.clone(), "up".into(), Some(nx), Some(ny), None, None));
                            }
                            if ui.button("ptr remove").clicked() {
                                self.human_gate("panel pointer");
                                self.send_cli(CliAction::Pointer(sel.clone(), "remove".into(), None, None, None, None));
                            }
                            if ui.button("trackpad on").clicked() {
                                self.human_gate("panel trackpad");
                                self.send_cli(CliAction::Trackpad(sel.clone(), true));
                            }
                            if ui.button("trackpad off").clicked() {
                                self.human_gate("panel trackpad");
                                self.send_cli(CliAction::Trackpad(sel.clone(), false));
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label("crown");
                            ui.add(egui::TextEdit::singleline(&mut self.crown_delta).desired_width(40.0));
                            if ui.button("turn").clicked() {
                                if let Ok(d) = self.crown_delta.trim().parse::<i32>() {
                                    self.human_gate("panel crown");
                                    self.send_cli(CliAction::Crown(sel.clone(), d));
                                }
                            }
                            for g in ["doubletap", "wristflick"] {
                                if ui.button(g).clicked() {
                                    self.human_gate("panel gesture");
                                    self.send_cli(CliAction::Gesture(sel.clone(), g.to_string()));
                                }
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.add(egui::Slider::new(&mut self.fold_angle, 0..=180).text("fold deg"));
                            if ui.button("fold angle").clicked() {
                                self.human_gate("panel fold");
                                self.send_cli(CliAction::FoldAngle(sel.clone(), self.fold_angle));
                            }
                            for p in ["folded", "unfolded", "half", "open"] {
                                if ui.button(p).clicked() {
                                    self.human_gate("panel fold");
                                    self.send_cli(CliAction::FoldPosture(sel.clone(), p.to_string()));
                                }
                            }
                        });
                    }
                    ui.separator();

                    ui.heading("System");
                    if let Some(sel) = self.selected_name() {
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Benchmark").clicked() {
                                self.send_cli(CliAction::Benchmark(sel.clone()));
                            }
                            if ui.button("AOT status").clicked() {
                                self.send_cli(CliAction::AotStatus);
                            }
                            if ui.button("Runtimes").clicked() {
                                self.send_cli(CliAction::RuntimeList);
                            }
                            if ui.button("Pairs").clicked() {
                                self.send_cli(CliAction::Pairs);
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label("GPU:");
                            for s in ["auto", "cpu", "intel", "amd", "nvidia"] {
                                if ui.button(s).clicked() {
                                    self.human_gate("panel gpu");
                                    self.send_cli(CliAction::GpuSet(sel.clone(), s.to_string()));
                                }
                            }
                        });
                    }
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Status").clicked() { self.send_cli(CliAction::StatusText); }
                        if ui.button("Dev status").clicked() { self.send_cli(CliAction::DevStatusText); }
                        if ui.button("Duo status").clicked() { self.send_cli(CliAction::DuoStatusText); }
                        if ui.button("Host").clicked() { self.send_cli(CliAction::HostInfo); }
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.pair_watch).hint_text("watch name").desired_width(90.0));
                        ui.add(egui::TextEdit::singleline(&mut self.pair_phone).hint_text("phone name").desired_width(90.0));
                        if ui.button("Pair").clicked() && !self.pair_watch.is_empty() && !self.pair_phone.is_empty() {
                            self.human_gate("panel pair");
                            self.send_cli(CliAction::Pair(self.pair_watch.clone(), self.pair_phone.clone()));
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.unpair_id).hint_text("pair uuid").desired_width(150.0));
                        if ui.button("Unpair").clicked() && !self.unpair_id.is_empty() {
                            self.human_gate("panel unpair");
                            self.send_cli(CliAction::Unpair(self.unpair_id.clone()));
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.xcode_xip).hint_text("Xcode.xip path").desired_width(180.0));
                        if ui.button("Setup Xcode").clicked() && !self.xcode_xip.is_empty() {
                            self.send_cli(CliAction::SetupXcode(self.xcode_xip.clone()));
                        }
                    });
                    ui.separator();

                    ui.heading("Console");
                    ui.horizontal_wrapped(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.console_cmd).hint_text("native devices --json").desired_width(200.0));
                        if ui.button("Run").clicked() {
                            let args: Vec<String> = self.console_cmd.split_whitespace().map(|s| s.to_string()).collect();
                            let allowed = ["native", "turbo", "vm", "snapshot", "iphone", "host", "dev", "drivers", "doctor", "profiles", "engine", "version"];
                            if !args.is_empty() && allowed.contains(&args[0].as_str()) {
                                self.human_gate("panel console");
                                self.send_cli(CliAction::Console(args));
                            } else {
                                self.log("console: first word must be a simbox subcommand (native/turbo/vm/...)".into());
                            }
                        }
                    });
                    egui::ScrollArea::vertical().id_salt("viewer-console").max_height(170.0).show(ui, |ui| {
                        if self.console_output.is_empty() {
                            ui.label("command output appears here");
                        } else {
                            ui.label(egui::RichText::new(&self.console_output).monospace().small());
                        }
                    });
                    ui.separator();

                    ui.heading("Log");
                    egui::ScrollArea::vertical()
                        .id_salt("log")
                        .max_height(190.0)
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            for line in &self.logs {
                                ui.label(egui::RichText::new(line).monospace().small());
                            }
                        });
                });
            });

        // ---- central canvas ----
        egui::CentralPanel::default().show(ui, |ui| {
            let avail = ui.available_rect_before_wrap();
            let fw = self.frame_size[0] as f32;
            let fh = self.frame_size[1] as f32;
            let rect = fit_rect(avail, fw, fh);
            let painter = ui.painter().clone();
            painter.rect_filled(
                avail,
                egui::CornerRadius::ZERO,
                Color32::from_rgb(28, 28, 32),
            );
            match &self.texture {
                Some(tex) => {
                    painter.image(
                        tex.id(),
                        rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
                None => {
                    painter.text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        format!(
                            "no frames yet
{}
boot a device or start the stream server",
                            self.stream_status
                        ),
                        FontId::proportional(16.0),
                        Color32::GRAY,
                    );
                }
            }
            if self.mode == Mode::Human {
                painter.text(
                    Pos2::new(rect.left() + 8.0, rect.top() + 8.0),
                    Align2::LEFT_TOP,
                    "YOU ARE DRIVING — agent paused",
                    FontId::proportional(13.0),
                    Color32::from_rgb(255, 170, 60),
                );
            }
            if let Some(g) = &self.ghost {
                let age = g.at.elapsed().as_secs_f32();
                if age < 2.0 {
                    let pos = Pos2::new(
                        rect.left() + rect.width() * g.x,
                        rect.top() + rect.height() * g.y,
                    );
                    let alpha = ((1.0 - age / 2.0) * 220.0) as u8;
                    painter.circle_filled(
                        pos,
                        10.0,
                        Color32::from_rgba_unmultiplied(255, 70, 60, alpha),
                    );
                }
            }

            if self.ax_overlay {
                if let Some([sw, sh]) = self.ax_screen {
                    let stroke = egui::Stroke::new(1.5, Color32::from_rgb(255, 170, 60));
                    let elements = self.ax_elements.clone();
                    for el in &elements {
                        if let Some([x, y, w, h]) = el.frame {
                            let x0 = rect.left() + rect.width() * (x / sw.max(1.0));
                            let y0 = rect.top() + rect.height() * (y / sh.max(1.0));
                            let x1 = rect.left() + rect.width() * ((x + w) / sw.max(1.0));
                            let y1 = rect.top() + rect.height() * ((y + h) / sh.max(1.0));
                            let pts = [
                                Pos2::new(x0, y0),
                                Pos2::new(x1, y0),
                                Pos2::new(x1, y1),
                                Pos2::new(x0, y1),
                            ];
                            for i in 0..4 {
                                painter.add(egui::Shape::line_segment(
                                    [pts[i], pts[(i + 1) % 4]],
                                    stroke,
                                ));
                            }
                        }
                    }
                }
            }

            // Pointer handling from the event queue (not per-frame polling,
            // which can miss a fast click that opens and closes between
            // repaints).
            let pos_opt = ui.input(|i| i.pointer.interact_pos());
            let inside = pos_opt.map(|p| rect.contains(p)).unwrap_or(false);
            let events: Vec<egui::Event> = ui.input(|i| i.events.clone());
            for ev in &events {
                match ev {
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        ..
                    } => {
                        if *pressed && rect.contains(*pos) {
                            self.takeover("canvas touch");
                            self.kbd_capture = true;
                            self.pointer_capture = true;
                            let n = norm_pos(rect, *pos);
                            self.last_touch_pos = n;
                            self.send_live(LiveCmd::TouchDown(n.0, n.1));
                            self.last_touch_sent = Instant::now();
                        } else if !*pressed && self.pointer_capture {
                            let n = norm_pos(rect, *pos);
                            self.send_live(LiveCmd::TouchUp(n.0, n.1));
                            self.pointer_capture = false;
                        }
                    }
                    egui::Event::PointerMoved(pos) if self.pointer_capture => {
                        let n = norm_pos(rect, *pos);
                        let moved = (n.0 - self.last_touch_pos.0).abs() > 0.001
                            || (n.1 - self.last_touch_pos.1).abs() > 0.001;
                        if moved && self.last_touch_sent.elapsed() > Duration::from_millis(16) {
                            self.last_touch_pos = n;
                            self.send_live(LiveCmd::TouchMove(n.0, n.1));
                            self.last_touch_sent = Instant::now();
                        }
                    }
                    _ => {}
                }
            }

            // Wheel -> device scroll (only over canvas, human mode).
            if self.mode == Mode::Human && inside {
                let delta = ui.input(|i| i.smooth_scroll_delta);
                if (delta.y.abs() > 20.0 || delta.x.abs() > 20.0)
                    && self.last_touch_sent.elapsed() > Duration::from_millis(50)
                {
                    let n = pos_opt.map(|p| norm_pos(rect, p)).unwrap_or((0.5, 0.5));
                    self.send_live(LiveCmd::Wheel(delta.x / 100.0, delta.y / 100.0, n.0, n.1));
                    self.last_touch_sent = Instant::now();
                }
            }

            // Keyboard capture while driving (canvas was clicked last).
            if self.mode == Mode::Human && self.kbd_capture {
                for ev in &events {
                    match ev {
                        egui::Event::Text(s)
                            if !s.chars().any(|c| c.is_control()) && !s.is_empty() =>
                        {
                            self.send_live(LiveCmd::Text(s.clone()));
                        }
                        egui::Event::Key { key, pressed, .. } => {
                            if let Some(u) = key_to_hid(*key) {
                                self.send_live(LiveCmd::Key(u, *pressed));
                            }
                        }
                        _ => {}
                    }
                }
            }
            // No unconditional repaint: the stream/worker threads wake the
            // UI with request_repaint() on new frames/events, and egui
            // repaints on input. Idle cost stays ~zero.
        });
        self.show_toasts(&ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_letterboxes() {
        let avail = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));
        let r = fit_rect(avail, 400.0, 800.0);
        assert!((r.width() - 300.0).abs() < 0.01);
        assert!((r.height() - 600.0).abs() < 0.01);
        assert!((r.center().x - 400.0).abs() < 0.01);
    }

    #[test]
    fn norm_clamps() {
        let r = Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(100.0, 200.0));
        assert_eq!(norm_pos(r, Pos2::new(60.0, 110.0)), (0.5, 0.5));
        assert_eq!(norm_pos(r, Pos2::new(-50.0, 999.0)), (0.0, 1.0));
    }

    #[test]
    fn hid_map() {
        assert_eq!(key_to_hid(egui::Key::Enter), Some(0x28));
        assert_eq!(key_to_hid(egui::Key::Backspace), Some(0x2a));
        assert_eq!(key_to_hid(egui::Key::ArrowUp), Some(0x52));
        assert_eq!(key_to_hid(egui::Key::A), None);
    }
}
