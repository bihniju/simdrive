//! simbox CLI backend: discovery, control verbs, AX snapshots.
//! Everything shells out to the simbox binary with argv lists (never a
//! shell string) wrapped in timeout, and parses --json where available.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::Command;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[allow(dead_code)]
pub struct DeviceInfo {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub os: String,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub installed: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[allow(dead_code)]
pub struct AxElement {
    #[serde(rename = "ref", default)]
    pub ref_id: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub frame: Option<[f32; 4]>,
    #[serde(default)]
    pub app: Option<String>,
    #[serde(default)]
    pub value: Option<serde_json::Value>,
}

impl AxElement {
    pub fn display_label(&self) -> String {
        let label = self.label.clone().unwrap_or_default();
        let role = self.role.clone().unwrap_or_default();
        let val = match &self.value {
            Some(serde_json::Value::String(s)) => format!(" = {s}"),
            Some(serde_json::Value::Bool(b)) => format!(" = {b}"),
            _ => String::new(),
        };
        if label.is_empty() {
            format!("@{} {}{}", self.ref_id, role, val)
        } else {
            format!("@{} {}: {}{}", self.ref_id, role, label, val)
        }
    }
    pub fn center(&self) -> Option<(f32, f32)> {
        self.frame.map(|[x, y, w, h]| (x + w / 2.0, y + h / 2.0))
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Snapshot {
    #[serde(default)]
    pub elements: Vec<AxElement>,
    #[serde(default)]
    pub screen: Option<[f32; 2]>,
    #[serde(default)]
    pub front: Option<Vec<String>>,
    /// True when the Lock Screen is up. simbox omits the field when
    /// unlocked, hence the default.
    #[serde(default)]
    pub locked: bool,
}

pub trait DeviceBackend {
    fn list_devices(&self) -> Result<Vec<DeviceInfo>, String>;
    fn boot(&self, name: &str) -> Result<String, String>;
    fn create_and_boot(&self, name: &str) -> Result<String, String>;
    fn stop(&self, name: &str) -> Result<String, String>;
    fn snapshot(&self, name: &str) -> Result<Snapshot, String>;
    /// Whether the device Lock Screen is up, per the AX snapshot.
    fn is_locked(&self, name: &str) -> Result<bool, String> {
        Ok(self.snapshot(name)?.locked)
    }
    fn tap_target(&self, name: &str, target: &str) -> Result<String, String>;
    fn type_text(&self, name: &str, text: &str, submit: bool) -> Result<String, String>;
    fn swipe_dir(&self, name: &str, dir: &str) -> Result<String, String>;
    fn button(&self, name: &str, button: &str) -> Result<String, String>;
    fn launch(&self, name: &str, bundle_id: &str) -> Result<String, String>;
    fn open_url(&self, name: &str, url: &str) -> Result<String, String>;
    fn biometric(&self, name: &str, action: &str) -> Result<String, String>;
    fn rotate(&self, name: &str, dir: &str) -> Result<String, String>;
    fn screenshot(
        &self,
        name: &str,
        out: &std::path::Path,
        scale: Option<u32>,
    ) -> Result<String, String>;
    fn serve_status(&self) -> Option<(String, String)>;
    fn serve_start(&self, phone: Option<&str>) -> Result<String, String>;
    fn presets(&self) -> Result<Vec<PresetInfo>, String>;
    fn models(&self, platform: &str) -> Result<Vec<ModelInfo>, String>;
    fn gpus(&self) -> Result<Vec<GpuInfo>, String>;
    fn gpu_set(&self, device: &str, selector: &str) -> Result<String, String>;
    fn delete(&self, name: &str, stop_first: bool) -> Result<String, String>;
    fn create_full(
        &self,
        name: &str,
        preset: Option<&str>,
        model: Option<&str>,
        gpu: Option<&str>,
    ) -> Result<String, String>;
    fn quick_enter(&self, name: &str) -> Result<String, String>;
    fn install(&self, name: &str, path: &str) -> Result<String, String>;
    fn launch_terminate(&self, name: &str, bundle_id: &str) -> Result<String, String>;
    fn type_full(
        &self,
        name: &str,
        text: &str,
        into: Option<&str>,
        clear: bool,
        submit: bool,
        keys: bool,
    ) -> Result<String, String>;
    fn tap_long(&self, name: &str, target: &str, ms: u64) -> Result<String, String>;
    fn swipe_coords(
        &self,
        name: &str,
        x1: i32,
        y1: i32,
        x2: i32,
        y2: i32,
        ms: Option<u32>,
    ) -> Result<String, String>;
    fn pointer(
        &self,
        name: &str,
        action: &str,
        nx: Option<f32>,
        ny: Option<f32>,
        dx: Option<i32>,
        dy: Option<i32>,
    ) -> Result<String, String>;
    fn trackpad(&self, name: &str, on: bool) -> Result<String, String>;
    fn orientation(&self, name: &str, target: Option<&str>) -> Result<String, String>;
    fn fidelity(&self, name: &str, level: Option<&str>) -> Result<String, String>;
    fn fold_posture(&self, name: &str, posture: &str) -> Result<String, String>;
    fn fold_angle(&self, name: &str, angle: i32) -> Result<String, String>;
    fn crown(&self, name: &str, delta: i32) -> Result<String, String>;
    fn gesture(&self, name: &str, kind: &str) -> Result<String, String>;
    fn pair(&self, watch: &str, phone: &str) -> Result<String, String>;
    fn unpair(&self, pair_id: &str) -> Result<String, String>;
    fn pairs(&self) -> Result<String, String>;
    fn pairs_activate(&self, pair_id: &str) -> Result<String, String>;
    fn pairs_together(&self, pair_id: &str, on: bool) -> Result<String, String>;
    fn setup_xcode_xip(&self, path: &str) -> Result<String, String>;
    fn serve_stop(&self) -> Result<String, String>;
    fn serve_link(&self, control: bool) -> Result<String, String>;
    fn console(&self, args: &[String]) -> Result<String, String>;
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PresetInfo {
    #[serde(default)]
    pub alias: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub platform: String,
    #[serde(default)]
    pub resolution: String,
    #[serde(default)]
    pub dual_display: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ModelInfo {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub identifier: String,
    #[serde(default)]
    pub platform: String,
    #[serde(default)]
    pub resolution: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct GpuInfo {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub vendor: String,
    #[serde(default)]
    pub gpu_type: String,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct PairInfo {
    #[serde(default)]
    pub pair_id: String,
    #[serde(default)]
    pub watch_name: String,
    #[serde(default)]
    pub watch_udid: String,
    #[serde(default)]
    pub phone_name: String,
    #[serde(default)]
    pub phone_udid: String,
    #[serde(default)]
    pub active: bool,
    #[serde(default)]
    pub together: bool,
    #[serde(default)]
    pub watch_state: String,
    #[serde(default)]
    pub phone_state: String,
}

/// Parse `simbox native pairs --json` (a bare array of pair records).
pub fn parse_pairs(text: &str) -> Result<Vec<PairInfo>, String> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| {
        format!(
            "bad pairs JSON: {e}: {}",
            text.chars().take(200).collect::<String>()
        )
    })?;
    let arr = if v.is_array() {
        v
    } else if let Some(pairs) = v.get("pairs") {
        pairs.clone()
    } else {
        return Err("pairs JSON is neither an array nor {\"pairs\": [...]}".into());
    };
    serde_json::from_value(arr).map_err(|e| format!("bad pairs shape: {e}"))
}

/// Replace serve tokens (?t=HEX and Bearer HEX) so logs/screenshots are safe to share.
pub fn redact_tokens(text: &str) -> String {
    fn hex_run(s: &str) -> usize {
        s.chars().take_while(|c| c.is_ascii_hexdigit()).count()
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    loop {
        let mut best: Option<(usize, usize)> = None; // (byte idx, token end offset from marker end)
        if let Some(i) = rest.find("?t=") {
            let n = hex_run(&rest[i + 3..]);
            if n >= 8 {
                best = Some((i, 3 + n));
            }
        }
        if let Some(i) = rest.find("Bearer ") {
            let n = hex_run(&rest[i + 7..]);
            if n >= 8 && best.map(|(bi, _)| i < bi).unwrap_or(true) {
                best = Some((i, 7 + n));
            }
        }
        match best {
            None => {
                out.push_str(rest);
                break;
            }
            Some((i, marker_and_token)) => {
                out.push_str(&rest[..i]);
                let marker = if rest[i..].starts_with("?t=") {
                    "?t="
                } else {
                    "Bearer "
                };
                out.push_str(marker);
                out.push_str("REDACTED");
                rest = &rest[i + marker_and_token..];
            }
        }
    }
    out
}

pub struct SimboxBackend;

fn run(args: &[&str], timeout_secs: u64) -> Result<String, String> {
    let out = Command::new("timeout")
        .arg(timeout_secs.to_string())
        .arg("simbox")
        .args(args)
        .output()
        .map_err(|e| format!("failed to spawn simbox: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    if out.status.success() {
        Ok(stdout)
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr).to_string();
        let detail = if stderr.trim().is_empty() {
            stdout
        } else {
            stderr
        };
        Err(format!(
            "simbox {} failed ({}): {}",
            args.join(" "),
            out.status,
            detail.trim().chars().take(600).collect::<String>()
        ))
    }
}

fn run_json<T: for<'de> Deserialize<'de>>(args: &[&str], timeout_secs: u64) -> Result<T, String> {
    let text = run(args, timeout_secs)?;
    serde_json::from_str(&text).map_err(|e| {
        format!(
            "bad JSON from simbox {}: {e}: {}",
            args.join(" "),
            text.chars().take(400).collect::<String>()
        )
    })
}

pub fn argv_boot(name: &str) -> Vec<String> {
    vec!["native".into(), "boot".into(), name.into(), "--json".into()]
}
pub fn argv_create(name: &str) -> Vec<String> {
    vec![
        "native".into(),
        "create".into(),
        name.into(),
        "--json".into(),
    ]
}
pub fn argv_stop(name: &str) -> Vec<String> {
    vec!["native".into(), "stop".into(), name.into(), "--json".into()]
}
pub fn argv_tap_target(name: &str, target: &str) -> Vec<String> {
    vec![
        "native".into(),
        "tap".into(),
        name.into(),
        target.into(),
        "--json".into(),
    ]
}
pub fn argv_type(name: &str, text: &str, submit: bool) -> Vec<String> {
    let mut v: Vec<String> = vec!["native".into(), "type".into(), name.into(), text.into()];
    if submit {
        v.push("--submit".into());
    }
    v.push("--json".into());
    v
}
pub fn argv_swipe(name: &str, dir: &str) -> Vec<String> {
    vec![
        "native".into(),
        "swipe".into(),
        name.into(),
        dir.into(),
        "--json".into(),
    ]
}
pub fn argv_button(name: &str, button: &str) -> Vec<String> {
    vec![
        "native".into(),
        "button".into(),
        name.into(),
        button.into(),
        "--json".into(),
    ]
}
pub fn argv_launch(name: &str, bid: &str) -> Vec<String> {
    vec![
        "native".into(),
        "launch".into(),
        name.into(),
        bid.into(),
        "--json".into(),
    ]
}
pub fn argv_open_url(name: &str, url: &str) -> Vec<String> {
    vec![
        "native".into(),
        "open-url".into(),
        name.into(),
        url.into(),
        "--json".into(),
    ]
}
pub fn argv_biometric(name: &str, action: &str) -> Vec<String> {
    vec![
        "native".into(),
        "biometric".into(),
        name.into(),
        action.into(),
        "--json".into(),
    ]
}
pub fn argv_rotate(name: &str, dir: &str) -> Vec<String> {
    vec![
        "native".into(),
        "rotate".into(),
        name.into(),
        dir.into(),
        "--json".into(),
    ]
}
pub fn argv_screenshot(name: &str, out: &std::path::Path, scale: Option<u32>) -> Vec<String> {
    let mut v = vec![
        "native".to_string(),
        "screenshot".to_string(),
        name.to_string(),
        "--out".to_string(),
        out.to_string_lossy().to_string(),
    ];
    if let Some(s) = scale {
        v.push("--scale".to_string());
        v.push(s.to_string());
    }
    v.push("--json".to_string());
    v
}
pub fn pairs_activate_args(pair_id: &str) -> Vec<String> {
    vec![
        "native".into(),
        "pairs".into(),
        "--activate".into(),
        pair_id.into(),
        "--json".into(),
    ]
}

pub fn pairs_together_args(pair_id: &str, on: bool) -> Vec<String> {
    vec![
        "native".into(),
        "pairs".into(),
        "--set-together".into(),
        pair_id.into(),
        if on { "on" } else { "off" }.into(),
        "--json".into(),
    ]
}

pub fn argv_serve_start(phone: Option<&str>) -> Vec<String> {
    let mut v = vec![
        "native".to_string(),
        "serve".to_string(),
        "start".to_string(),
        "--json".to_string(),
    ];
    if let Some(p) = phone {
        v.push("--phone".to_string());
        v.push(p.to_string());
    }
    v
}

pub fn argv_delete(name: &str, stop_first: bool) -> Vec<String> {
    let mut v = vec!["native".to_string(), "delete".to_string()];
    if stop_first {
        v.push("--stop".to_string());
    }
    v.push(name.to_string());
    v.push("--json".to_string());
    v
}
pub fn argv_create_full(
    name: &str,
    preset: Option<&str>,
    model: Option<&str>,
    gpu: Option<&str>,
) -> Vec<String> {
    let mut v = vec!["native".to_string(), "create".to_string(), name.to_string()];
    if let Some(p) = preset {
        v.push("--preset".into());
        v.push(p.into());
    }
    if let Some(m) = model {
        v.push("--model".into());
        v.push(m.into());
    }
    if let Some(g) = gpu {
        v.push("--gpu".into());
        v.push(g.into());
    }
    v.push("--json".into());
    v
}
pub fn argv_install(name: &str, path: &str) -> Vec<String> {
    vec![
        "native".into(),
        "install".into(),
        name.into(),
        path.into(),
        "--json".into(),
    ]
}
pub fn argv_launch_terminate(name: &str, bid: &str) -> Vec<String> {
    vec![
        "native".into(),
        "launch".into(),
        "--terminate".into(),
        name.into(),
        bid.into(),
        "--json".into(),
    ]
}
pub fn argv_type_full(
    name: &str,
    text: &str,
    into: Option<&str>,
    clear: bool,
    submit: bool,
    keys: bool,
) -> Vec<String> {
    let mut v: Vec<String> = vec!["native".into(), "type".into()];
    if let Some(t) = into {
        v.push("--into".into());
        v.push(t.into());
    }
    if clear {
        v.push("--clear".into());
    }
    if submit {
        v.push("--submit".into());
    }
    if keys {
        v.push("--keys".into());
    }
    v.push(name.into());
    v.push(text.into());
    v.push("--json".into());
    v
}
pub fn argv_tap_long(name: &str, target: &str, ms: u64) -> Vec<String> {
    vec![
        "native".into(),
        "tap".into(),
        "--long-press-ms".into(),
        ms.to_string(),
        name.into(),
        target.into(),
        "--json".into(),
    ]
}
pub fn argv_swipe_coords(
    name: &str,
    x1: i32,
    y1: i32,
    x2: i32,
    y2: i32,
    ms: Option<u32>,
) -> Vec<String> {
    let mut v = vec![
        "native".to_string(),
        "swipe".to_string(),
        "--coords".to_string(),
        x1.to_string(),
        y1.to_string(),
        x2.to_string(),
        y2.to_string(),
    ];
    if let Some(m) = ms {
        v.push("--ms".into());
        v.push(m.to_string());
    }
    let (dx, dy) = (x2 - x1, y2 - y1);
    let dir = if dy.abs() >= dx.abs() {
        if dy >= 0 {
            "down"
        } else {
            "up"
        }
    } else if dx >= 0 {
        "right"
    } else {
        "left"
    };
    v.push(name.into());
    v.push(dir.into());
    v.push("--json".into());
    v
}
pub fn argv_pointer(
    name: &str,
    action: &str,
    nx: Option<f32>,
    ny: Option<f32>,
    dx: Option<i32>,
    dy: Option<i32>,
) -> Vec<String> {
    let mut v = vec!["native".to_string(), "pointer".to_string()];
    if let Some(vv) = dx {
        v.push("--dx".into());
        v.push(vv.to_string());
    }
    if let Some(vv) = dy {
        v.push("--dy".into());
        v.push(vv.to_string());
    }
    if let Some(vv) = nx {
        v.push("--nx".into());
        v.push(vv.to_string());
    }
    if let Some(vv) = ny {
        v.push("--ny".into());
        v.push(vv.to_string());
    }
    v.push(name.into());
    v.push(action.into());
    v.push("--json".into());
    v
}

/// Parse serve status output text into (host:port, control token).
/// First ?t= token in the text belongs to the control (watch and drive) URL.
pub fn parse_serve_status(text: &str) -> Option<(String, String)> {
    let host_start = text.find("http://")? + 7;
    let rest = &text[host_start..];
    let host_end = rest.find('/').unwrap_or(rest.len());
    let host = rest[..host_end].trim().to_string();
    if host.is_empty() {
        return None;
    }
    let tok_start = text.find("?t=")? + 3;
    let token: String = text[tok_start..]
        .chars()
        .take_while(|c| c.is_ascii_hexdigit())
        .collect();
    if token.is_empty() {
        return None;
    }
    Some((host, token))
}

fn refs(args: &[String]) -> Vec<&str> {
    args.iter().map(|s| s.as_str()).collect()
}

impl DeviceBackend for SimboxBackend {
    fn list_devices(&self) -> Result<Vec<DeviceInfo>, String> {
        run_json(&["native", "devices", "--json"], 30)
    }
    fn boot(&self, name: &str) -> Result<String, String> {
        run(&refs(&argv_boot(name)), 240)
    }
    fn create_and_boot(&self, name: &str) -> Result<String, String> {
        let created = run(&refs(&argv_create(name)), 120)?;
        let booted = run(&refs(&argv_boot(name)), 240)?;
        Ok(format!(
            "{created}
{booted}"
        ))
    }
    fn stop(&self, name: &str) -> Result<String, String> {
        run(&refs(&argv_stop(name)), 120)
    }
    fn snapshot(&self, name: &str) -> Result<Snapshot, String> {
        #[derive(Deserialize)]
        struct Wrap {
            snapshot: Snapshot,
        }
        let wrap: Wrap = run_json(&["native", "snapshot", name, "--json"], 30)?;
        Ok(wrap.snapshot)
    }
    fn tap_target(&self, name: &str, target: &str) -> Result<String, String> {
        run(&refs(&argv_tap_target(name, target)), 30)
    }
    fn type_text(&self, name: &str, text: &str, submit: bool) -> Result<String, String> {
        run(&refs(&argv_type(name, text, submit)), 60)
    }
    fn swipe_dir(&self, name: &str, dir: &str) -> Result<String, String> {
        run(&refs(&argv_swipe(name, dir)), 30)
    }
    fn button(&self, name: &str, button: &str) -> Result<String, String> {
        run(&refs(&argv_button(name, button)), 30)
    }
    fn launch(&self, name: &str, bundle_id: &str) -> Result<String, String> {
        run(&refs(&argv_launch(name, bundle_id)), 120)
    }
    fn open_url(&self, name: &str, url: &str) -> Result<String, String> {
        run(&refs(&argv_open_url(name, url)), 120)
    }
    fn biometric(&self, name: &str, action: &str) -> Result<String, String> {
        run(&refs(&argv_biometric(name, action)), 30)
    }
    fn rotate(&self, name: &str, dir: &str) -> Result<String, String> {
        run(&refs(&argv_rotate(name, dir)), 30)
    }
    fn screenshot(
        &self,
        name: &str,
        out: &std::path::Path,
        scale: Option<u32>,
    ) -> Result<String, String> {
        run(&refs(&argv_screenshot(name, out, scale)), 60)
    }

    fn presets(&self) -> Result<Vec<PresetInfo>, String> {
        run_json(&["native", "presets", "--json"], 30)
    }
    fn models(&self, platform: &str) -> Result<Vec<ModelInfo>, String> {
        let a: Vec<&str> = if platform.is_empty() {
            vec!["native", "models", "--json"]
        } else {
            vec!["native", "models", "--platform", platform, "--json"]
        };
        run_json(&a, 30)
    }
    fn gpus(&self) -> Result<Vec<GpuInfo>, String> {
        #[derive(Deserialize)]
        struct Doc {
            #[serde(default)]
            gpus: Vec<GpuInfo>,
        }
        let doc: Doc = run_json(&["native", "gpus", "--json"], 30)?;
        Ok(doc.gpus)
    }
    fn gpu_set(&self, device: &str, selector: &str) -> Result<String, String> {
        run(
            &[
                "native", "gpus", "--device", device, "--set", selector, "--json",
            ],
            30,
        )
    }
    fn delete(&self, name: &str, stop_first: bool) -> Result<String, String> {
        run(&refs(&argv_delete(name, stop_first)), 180)
    }
    fn create_full(
        &self,
        name: &str,
        preset: Option<&str>,
        model: Option<&str>,
        gpu: Option<&str>,
    ) -> Result<String, String> {
        let created = run(&refs(&argv_create_full(name, preset, model, gpu)), 180)?;
        let booted = run(&refs(&argv_boot(name)), 300)?;
        Ok(format!("{created}\n{booted}"))
    }
    fn quick_enter(&self, name: &str) -> Result<String, String> {
        match run(&refs(&argv_boot(name)), 300) {
            Ok(o) => Ok(o),
            Err(e) => {
                let created = run(&refs(&argv_create(name)), 180)?;
                let booted = run(&refs(&argv_boot(name)), 300)?;
                Ok(format!(
                    "boot failed ({e}); created + booted.\n{created}\n{booted}"
                ))
            }
        }
    }
    fn install(&self, name: &str, path: &str) -> Result<String, String> {
        run(&refs(&argv_install(name, path)), 360)
    }
    fn launch_terminate(&self, name: &str, bundle_id: &str) -> Result<String, String> {
        run(&refs(&argv_launch_terminate(name, bundle_id)), 120)
    }
    fn type_full(
        &self,
        name: &str,
        text: &str,
        into: Option<&str>,
        clear: bool,
        submit: bool,
        keys: bool,
    ) -> Result<String, String> {
        run(
            &refs(&argv_type_full(name, text, into, clear, submit, keys)),
            90,
        )
    }
    fn tap_long(&self, name: &str, target: &str, ms: u64) -> Result<String, String> {
        run(&refs(&argv_tap_long(name, target, ms)), 30)
    }
    fn swipe_coords(
        &self,
        name: &str,
        x1: i32,
        y1: i32,
        x2: i32,
        y2: i32,
        ms: Option<u32>,
    ) -> Result<String, String> {
        run(&refs(&argv_swipe_coords(name, x1, y1, x2, y2, ms)), 30)
    }
    fn pointer(
        &self,
        name: &str,
        action: &str,
        nx: Option<f32>,
        ny: Option<f32>,
        dx: Option<i32>,
        dy: Option<i32>,
    ) -> Result<String, String> {
        run(&refs(&argv_pointer(name, action, nx, ny, dx, dy)), 30)
    }
    fn trackpad(&self, name: &str, on: bool) -> Result<String, String> {
        run(
            &[
                "native",
                "trackpad",
                name,
                if on { "on" } else { "off" },
                "--json",
            ],
            30,
        )
    }
    fn orientation(&self, name: &str, target: Option<&str>) -> Result<String, String> {
        let mut a = vec!["native", "orientation", name];
        if let Some(t) = target {
            a.push(t);
        }
        a.push("--json");
        run(&a, 30)
    }
    fn fidelity(&self, name: &str, level: Option<&str>) -> Result<String, String> {
        let mut a = vec!["native", "fidelity", name];
        if let Some(t) = level {
            a.push(t);
        }
        a.push("--json");
        run(&a, 30)
    }
    fn fold_posture(&self, name: &str, posture: &str) -> Result<String, String> {
        run(
            &["native", "fold", "--posture", posture, name, "--json"],
            60,
        )
    }
    fn fold_angle(&self, name: &str, angle: i32) -> Result<String, String> {
        run(
            &[
                "native",
                "fold",
                "--angle",
                &angle.to_string(),
                name,
                "--json",
            ],
            60,
        )
    }
    fn crown(&self, name: &str, delta: i32) -> Result<String, String> {
        run(&["native", "crown", name, &delta.to_string(), "--json"], 30)
    }
    fn gesture(&self, name: &str, kind: &str) -> Result<String, String> {
        run(&["native", "gesture", name, kind, "--json"], 30)
    }
    fn pair(&self, watch: &str, phone: &str) -> Result<String, String> {
        run(&["native", "pair", watch, phone, "--json"], 60)
    }
    fn unpair(&self, pair_id: &str) -> Result<String, String> {
        run(&["native", "unpair", pair_id, "--json"], 60)
    }
    fn pairs(&self) -> Result<String, String> {
        run(&["native", "pairs", "--json"], 30)
    }
    fn pairs_activate(&self, pair_id: &str) -> Result<String, String> {
        run(&refs(&pairs_activate_args(pair_id)), 60)
    }
    fn pairs_together(&self, pair_id: &str, on: bool) -> Result<String, String> {
        run(&refs(&pairs_together_args(pair_id, on)), 60)
    }
    fn setup_xcode_xip(&self, path: &str) -> Result<String, String> {
        run(&["native", "setup-xcode", "--xip", path, "--json"], 900)
    }
    fn serve_stop(&self) -> Result<String, String> {
        run(&["native", "serve", "stop", "--json"], 30)
    }
    fn serve_link(&self, control: bool) -> Result<String, String> {
        let mut a = vec!["native", "serve", "link"];
        if control {
            a.push("--control");
        }
        a.push("--json");
        run(&a, 30)
    }
    fn console(&self, args: &[String]) -> Result<String, String> {
        let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        run(&refs, 300)
    }

    fn serve_status(&self) -> Option<(String, String)> {
        let text = run(&["native", "serve", "status", "--json"], 20).ok()?;
        let doc: serde_json::Value = serde_json::from_str(&text).ok()?;
        let output = doc.get("output")?.as_str()?;
        parse_serve_status(output)
    }
    fn serve_start(&self, phone: Option<&str>) -> Result<String, String> {
        run(&refs(&argv_serve_start(phone)), 45)
    }
}

pub fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn frame_temp_path() -> PathBuf {
    std::env::temp_dir().join("simdrive-frame.png")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_serve_status_sample() {
        let text = "x86sim serve: pid 120571, listening on 127.0.0.1:8080
control (watch and drive):
  local        http://127.0.0.1:8080/?t=861c668fa4cf523a63633eaf463886eb
view only:
  local        http://127.0.0.1:8080/?t=0d2dae480cce2061ce06d1a67692efaf
";
        let (host, token) = parse_serve_status(text).expect("parse");
        assert_eq!(host, "127.0.0.1:8080");
        assert_eq!(token, "861c668fa4cf523a63633eaf463886eb");
    }

    #[test]
    fn redacts_tokens() {
        let s = "http://127.0.0.1:8080/?t=861c668fa4cf523a63633eaf463886eb Bearer abcdef0123456789";
        let r = redact_tokens(s);
        assert!(r.contains("?t=REDACTED"), "{r}");
        assert!(r.contains("Bearer REDACTED"), "{r}");
        assert!(!r.contains("861c668"), "{r}");
    }

    #[test]
    fn argv_create_full_and_delete() {
        assert_eq!(
            argv_create_full("myphone", Some("iphone-18-pro"), None, Some("intel")),
            vec![
                "native",
                "create",
                "myphone",
                "--preset",
                "iphone-18-pro",
                "--gpu",
                "intel",
                "--json"
            ]
        );
        assert_eq!(
            argv_delete("d", true),
            vec!["native", "delete", "--stop", "d", "--json"]
        );
        assert!(argv_swipe_coords("d", 0, 100, 0, 0, None).contains(&"up".to_string()));
    }

    #[test]
    fn parse_pairs_array_and_wrapped() {
        let bare = r#"[
            {"pair_id":"ABC-1","watch_name":"watch","watch_udid":"w1",
             "phone_name":"phone","phone_udid":"p1","active":true,
             "together":true,"watch_state":"running","phone_state":"running"}
        ]"#;
        let pairs = parse_pairs(bare).expect("bare array");
        assert_eq!(pairs.len(), 1);
        assert_eq!(pairs[0].pair_id, "ABC-1");
        assert_eq!(pairs[0].watch_name, "watch");
        assert!(pairs[0].active);

        let wrapped = r#"{"pairs":[{"pair_id":"P2","together":false}]}"#;
        let pairs = parse_pairs(wrapped).expect("wrapped");
        assert_eq!(pairs[0].pair_id, "P2");
        assert!(!pairs[0].together);

        assert!(parse_pairs(r#"{"other":1}"#).is_err());
        assert!(parse_pairs("not json").is_err());
    }

    #[test]
    fn argv_pairs_mutations() {
        assert_eq!(
            pairs_activate_args("P1"),
            vec!["native", "pairs", "--activate", "P1", "--json"]
        );
        assert_eq!(
            pairs_together_args("P1", false),
            vec!["native", "pairs", "--set-together", "P1", "off", "--json"]
        );
    }

    #[test]
    fn argv_shapes() {
        assert_eq!(
            argv_tap_target("iphone18pro", "@e3"),
            vec!["native", "tap", "iphone18pro", "@e3", "--json"]
        );
        assert_eq!(
            argv_type("d", "hi", true),
            vec!["native", "type", "d", "hi", "--submit", "--json"]
        );
        assert_eq!(
            argv_swipe("d", "up"),
            vec!["native", "swipe", "d", "up", "--json"]
        );
    }
}
