//! egui application: device canvas, co-drive takeover, agent-controls panel.

use crate::arbiter::{self, Mode};
use crate::simbox::{AxElement, DeviceInfo};
use crate::stream::{FrameSlot, LiveCmd, StreamEvent};
use crate::worker::{CliAction, CliEvent};
use egui::{Align2, Color32, Context, FontId, Pos2, Rect, Vec2};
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

pub struct SimApp {
    mode: Mode,
    devices: Vec<DeviceInfo>,
    selected: Option<String>,
    new_name: String,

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
}

impl SimApp {
    pub fn new(ctx: Context, initial_device: Option<String>) -> Self {
        let (cmd_tx, cmd_rx) = std::sync::mpsc::channel::<LiveCmd>();
        let frame_slot = FrameSlot::new();
        let (sev_tx, sev_rx) = std::sync::mpsc::channel::<StreamEvent>();
        let _ = crate::stream::spawn(
            cmd_rx,
            frame_slot.clone(),
            sev_tx,
            initial_device.clone(),
            ctx.clone(),
        );
        let (cli_tx, cli_rx) = std::sync::mpsc::channel::<CliAction>();
        let (cev_tx, cev_rx) = std::sync::mpsc::channel::<CliEvent>();
        let _ = crate::worker::spawn(cli_rx, cev_tx, ctx.clone());

        let state = arbiter::load();
        let mut app = Self {
            mode: state.mode,
            devices: Vec::new(),
            selected: initial_device.clone(),
            new_name: initial_device.unwrap_or_else(|| "iphone18pro".to_string()),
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
        };
        app.log("simdrive starting; discovering devices...".into());
        if app.mode == Mode::Human {
            app.log("resumed in HUMAN mode (agent paused). Press Release when done.".into());
        }
        app.send_cli(CliAction::Devices);
        app
    }

    fn log(&mut self, msg: String) {
        self.logs.push_back(msg);
        while self.logs.len() > 200 {
            self.logs.pop_front();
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
        self.ax_elements.clear();
        self.fallback_active = false;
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

    fn poll_channels(&mut self, ctx: &Context) {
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
        if silent && !self.busy && Instant::now() >= self.next_poll_at {
            if let Some(name) = self.selected_name() {
                self.send_cli(CliAction::ScreenshotFrame(name));
            }
            self.next_poll_at = Instant::now() + Duration::from_secs(5);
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

        // ---- top bar ----
        egui::Panel::top("top").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("simdrive");
                ui.label("iOS simulator viewer + co-drive");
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

        // ---- right panel: agent controls ----
        egui::Panel::right("panel")
            .default_size(340.0)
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
                    ui.horizontal(|ui| {
                        ui.label("name");
                        ui.add(egui::TextEdit::singleline(&mut self.new_name).desired_width(120.0));
                    });
                    ui.horizontal(|ui| {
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
                    ui.horizontal(|ui| {
                        if let Some(sel) = self.selected_name() {
                            if ui.button("Snapshot").clicked() {
                                self.send_cli(CliAction::Snapshot(sel.clone()));
                            }
                            if ui.button("Screenshot (save)").clicked() {
                                self.send_cli(CliAction::ScreenshotSave(sel.clone()));
                            }
                        }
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
                            for el in &elements {
                                if ui
                                    .button(el.display_label())
                                    .on_hover_text(format!("{:?}", el.frame))
                                    .clicked()
                                {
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
                    ui.horizontal(|ui| {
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
                    ui.separator();

                    ui.heading("Swipe / buttons");
                    if let Some(sel) = self.selected_name() {
                        ui.horizontal(|ui| {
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
                        ui.horizontal(|ui| {
                            for b in ["home", "lock", "volup", "voldown", "side"] {
                                if ui.button(b).clicked() {
                                    self.human_gate("panel button");
                                    self.send_cli(CliAction::Button(sel.clone(), b.to_string()));
                                }
                            }
                        });
                    }
                    ui.separator();

                    ui.heading("Launch / URL");
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.bundle_id)
                                .hint_text("com.example.app")
                                .desired_width(180.0),
                        );
                        if let Some(sel) = self.selected_name() {
                            if ui.button("Launch").clicked() && !self.bundle_id.is_empty() {
                                self.human_gate("panel launch");
                                self.send_cli(CliAction::Launch(sel, self.bundle_id.clone()));
                            }
                        }
                    });
                    ui.horizontal(|ui| {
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
                    ui.separator();

                    ui.heading("FaceID / rotate");
                    if let Some(sel) = self.selected_name() {
                        ui.horizontal(|ui| {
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
                        ui.horizontal(|ui| {
                            for dir in ["left", "right"] {
                                if ui.button(format!("rotate {dir}")).clicked() {
                                    self.human_gate("panel rotate");
                                    self.send_cli(CliAction::Rotate(sel.clone(), dir.to_string()));
                                }
                            }
                        });
                    }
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
                        egui::Event::Text(s) => {
                            if !s.chars().any(|c| c.is_control()) && !s.is_empty() {
                                self.send_live(LiveCmd::Text(s.clone()));
                            }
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
