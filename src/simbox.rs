//! simbox CLI backend: discovery, control verbs, AX snapshots.
//! Everything shells out to the simbox binary with argv lists (never a
//! shell string) wrapped in timeout, and parses --json where available.

use serde::Deserialize;
use std::path::PathBuf;
use std::process::Command;

#[derive(Debug, Clone, Deserialize)]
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

#[derive(Debug, Clone, Deserialize)]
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

#[derive(Debug, Clone, Deserialize)]
pub struct Snapshot {
    #[serde(default)]
    pub elements: Vec<AxElement>,
    #[serde(default)]
    pub screen: Option<[f32; 2]>,
    #[serde(default)]
    pub front: Option<Vec<String>>,
}

pub trait DeviceBackend {
    fn list_devices(&self) -> Result<Vec<DeviceInfo>, String>;
    fn boot(&self, name: &str) -> Result<String, String>;
    fn create_and_boot(&self, name: &str) -> Result<String, String>;
    fn stop(&self, name: &str) -> Result<String, String>;
    fn snapshot(&self, name: &str) -> Result<Snapshot, String>;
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
