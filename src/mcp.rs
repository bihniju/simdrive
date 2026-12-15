//! simdrive mcp: Model Context Protocol server over stdio.
//!
//! Speaks newline-delimited JSON-RPC 2.0 on stdin/stdout and forwards tool
//! calls to the running desktop app through simdrive_core::control. When the
//! app is not running, read-only device tools and the gate still work
//! directly through simbox and the arbiter state file. Logs go to stderr so
//! stdout stays protocol-only.

use serde_json::{json, Value};
use simdrive_core::arbiter::{self, Mode};
use simdrive_core::control::{Client, APP_NOT_RUNNING};
use simdrive_core::simbox::{DeviceBackend, SimboxBackend};
use std::io::{BufRead, Write};

const PROTOCOL_VERSION: &str = "2024-11-05";

const INSTRUCTIONS: &str = "simdrive is a desktop co-driver for simbox iOS simulators. \
Call simdrive_status first. simdrive_* device tools drive the simulator; simdrive_ui_* tools \
drive the simdrive window itself (a visible blue agent cursor moves and clicks). Every \
mutating call is gated: while a human is driving you get HUMAN_DRIVING and must pause until \
the human releases the gate. Never release the gate to override a human unless the user \
explicitly asks you to.";

/// Run the stdio MCP server until stdin closes.
pub fn serve() -> i32 {
    eprintln!(
        "simdrive mcp: stdio JSON-RPC server; desktop control socket {}",
        simdrive_core::control::socket_path().display()
    );
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    let mut client: Option<Client> = None;
    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let msg: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(e) => {
                let _ = writeln!(
                    out,
                    "{}",
                    json!({"jsonrpc": "2.0", "id": Value::Null,
                           "error": {"code": -32700, "message": format!("parse error: {e}")}})
                );
                let _ = out.flush();
                continue;
            }
        };
        if let Some(resp) = handle(&msg, &mut client) {
            let _ = writeln!(out, "{resp}");
            let _ = out.flush();
        }
    }
    0
}

fn handle(msg: &Value, client: &mut Option<Client>) -> Option<Value> {
    let id = msg.get("id").cloned();
    let method = msg
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let params = msg.get("params").cloned().unwrap_or(Value::Null);
    let outcome: Result<Value, (i64, String)> = match method {
        "initialize" => Ok(json!({
            "protocolVersion": PROTOCOL_VERSION,
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "simdrive", "version": env!("CARGO_PKG_VERSION") },
            "instructions": INSTRUCTIONS,
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools() })),
        "tools/call" => {
            let name = params
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            match call_tool(name, &args, client) {
                Ok(v) => Ok(json!({
                    "content": [{ "type": "text", "text": text_of(&v) }],
                    "isError": false,
                })),
                Err(e) => Ok(json!({
                    "content": [{ "type": "text", "text": e }],
                    "isError": true,
                })),
            }
        }
        "notifications/initialized" | "notifications/cancelled" => return None,
        other => Err((-32601, format!("method not found: {other}"))),
    };
    let id = id?;
    Some(match outcome {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err((code, message)) => {
            json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
        }
    })
}

fn text_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => serde_json::to_string_pretty(other).unwrap_or_else(|_| other.to_string()),
    }
}

fn not_running(err: &str) -> bool {
    err.starts_with(APP_NOT_RUNNING)
}

/// Forward a call to the desktop app, reconnecting once if the socket died.
fn bridge(client: &mut Option<Client>, method: &str, params: Value) -> Result<Value, String> {
    if client.is_none() {
        *client = Some(Client::connect()?);
    }
    let res = client
        .as_mut()
        .expect("client present")
        .call(method, params.clone());
    match res {
        Err(e) if e.contains("control socket") => {
            *client = Client::connect().ok();
            match client.as_mut() {
                Some(c) => c.call(method, params),
                None => Err(e),
            }
        }
        other => other,
    }
}

fn call_tool(name: &str, args: &Value, client: &mut Option<Client>) -> Result<Value, String> {
    match name {
        "simdrive_status" => match bridge(client, "app.status", json!({})) {
            Ok(v) => Ok(v),
            Err(e) if not_running(&e) => Ok(json!({
                "desktop": false,
                "gate": arbiter::load().mode.as_str(),
                "current": Value::Null,
                "hint": "start simdrive-desktop for device and UI tools",
            })),
            Err(e) => Err(e),
        },
        "simdrive_gate_claim" => {
            let device = args.get("device").and_then(Value::as_str);
            match bridge(client, "gate.claim", json!({ "device": device })) {
                Ok(v) => Ok(v),
                Err(e) if not_running(&e) => {
                    arbiter::save(Mode::Human, device).map_err(|e| e.to_string())?;
                    Ok(json!({ "gate": "human", "desktop": false }))
                }
                Err(e) => Err(e),
            }
        }
        "simdrive_gate_release" => {
            let device = args.get("device").and_then(Value::as_str);
            match bridge(client, "gate.release", json!({ "device": device })) {
                Ok(v) => Ok(v),
                Err(e) if not_running(&e) => {
                    arbiter::save(Mode::Agent, device).map_err(|e| e.to_string())?;
                    Ok(json!({ "gate": "agent", "desktop": false }))
                }
                Err(e) => Err(e),
            }
        }
        "simdrive_devices" => match bridge(client, "devices.list", json!({})) {
            Ok(v) => Ok(v),
            Err(e) if not_running(&e) => {
                let devices = SimboxBackend.list_devices()?;
                serde_json::to_value(devices).map_err(|e| e.to_string())
            }
            Err(e) => Err(e),
        },
        "simdrive_pairs" => match bridge(client, "pairs.list", json!({})) {
            Ok(v) => Ok(v),
            Err(e) if not_running(&e) => {
                let text = SimboxBackend.pairs()?;
                Ok(serde_json::from_str(&text).unwrap_or(Value::String(text)))
            }
            Err(e) => Err(e),
        },
        _ => {
            let method = tool_method(name).ok_or_else(|| format!("unknown tool: {name}"))?;
            bridge(client, method, args.clone())
        }
    }
}

fn tool_method(name: &str) -> Option<&'static str> {
    Some(match name {
        "simdrive_device_enter" => "device.enter",
        "simdrive_device_leave" => "device.leave",
        "simdrive_device_boot" => "device.boot",
        "simdrive_device_stop" => "device.stop",
        "simdrive_tap" => "device.tap",
        "simdrive_tap_ax" => "device.tap_ax",
        "simdrive_type" => "device.type",
        "simdrive_swipe" => "device.swipe",
        "simdrive_button" => "device.button",
        "simdrive_screenshot" => "device.screenshot",
        "simdrive_ax" => "device.ax",
        "simdrive_device_locked" => "device.locked",
        "simdrive_siri_set" => "device.siri",
        "simdrive_device_lean" => "device.lean",
        "simdrive_device_freeze" => "device.freeze",
        "simdrive_device_thaw" => "device.thaw",
        "simdrive_install" => "device.install",
        "simdrive_launch" => "device.launch",
        "simdrive_ui_elements" => "ui.elements",
        "simdrive_ui_click" => "ui.click",
        "simdrive_ui_type" => "ui.type",
        "simdrive_ui_key" => "ui.key",
        "simdrive_ui_scroll" => "ui.scroll",
        "simdrive_ui_toast" => "ui.toast",
        "simdrive_ui_cursor" => "ui.cursor",
        _ => return None,
    })
}

// ---------- tool schemas ----------

fn device_prop() -> Value {
    json!({
        "type": "string",
        "description": "Simulator name. Defaults to the device open in the simdrive desktop app."
    })
}

fn t(name: &str, description: &str, properties: Value, required: &[&str]) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": {
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false,
        },
    })
}

fn tools() -> Value {
    json!([
        t(
            "simdrive_status",
            "Report the takeover gate (agent or human), the simulator open in simdrive, and whether the desktop app is reachable. Call this before driving.",
            json!({}),
            &[]
        ),
        t(
            "simdrive_devices",
            "List simbox simulators with name, model, OS, state and id.",
            json!({}),
            &[]
        ),
        t(
            "simdrive_device_enter",
            "Open a simulator in the simdrive viewer. Starts the live stream and attaches the device.",
            json!({ "device": device_prop() }),
            &["device"]
        ),
        t(
            "simdrive_device_leave",
            "Leave the viewer and go back to the simulator list.",
            json!({}),
            &[]
        ),
        t(
            "simdrive_device_boot",
            "Boot a stopped simulator and wait for simbox to report it started.",
            json!({ "device": device_prop() }),
            &["device"]
        ),
        t(
            "simdrive_device_stop",
            "Shut down a running simulator.",
            json!({ "device": device_prop() }),
            &["device"]
        ),
        t(
            "simdrive_tap",
            "Tap the device screen at normalized coordinates (0..1, origin top-left). Sends touch down and up.",
            json!({
                "device": device_prop(),
                "x": { "type": "number", "minimum": 0, "maximum": 1, "description": "Horizontal position, 0 left to 1 right." },
                "y": { "type": "number", "minimum": 0, "maximum": 1, "description": "Vertical position, 0 top to 1 bottom." },
            }),
            &["x", "y"]
        ),
        t(
            "simdrive_tap_ax",
            "Tap an accessibility element by its AX ref (for example e12) from simdrive_ax.",
            json!({
                "device": device_prop(),
                "target": { "type": "string", "description": "AX ref such as e12." },
            }),
            &["target"]
        ),
        t(
            "simdrive_type",
            "Type text into the device. Goes to the focused field, or to the AX ref in 'into'. clear empties the field first; submit presses Enter.",
            json!({
                "device": device_prop(),
                "text": { "type": "string", "description": "Text to type." },
                "into": { "type": "string", "description": "Optional AX ref of the field to type into." },
                "clear": { "type": "boolean", "description": "Clear the field before typing." },
                "submit": { "type": "boolean", "description": "Press Enter after typing." },
            }),
            &["text"]
        ),
        t(
            "simdrive_swipe",
            "Swipe on the device. Give dir (up, down, left, right) or the four device-pixel coordinates x1,y1,x2,y2.",
            json!({
                "device": device_prop(),
                "dir": { "type": "string", "enum": ["up", "down", "left", "right"] },
                "x1": { "type": "integer" },
                "y1": { "type": "integer" },
                "x2": { "type": "integer" },
                "y2": { "type": "integer" },
                "ms": { "type": "integer", "description": "Duration in milliseconds for a coordinate swipe." },
            }),
            &[]
        ),
        t(
            "simdrive_button",
            "Press a hardware button on the device: home, lock, volume-up, volume-down, action.",
            json!({
                "device": device_prop(),
                "button": { "type": "string", "description": "Button name understood by simbox native button." },
            }),
            &["button"]
        ),
        t(
            "simdrive_screenshot",
            "Save a PNG screenshot of the device and return the file path.",
            json!({
                "device": device_prop(),
                "path": { "type": "string", "description": "Optional output path; defaults to a file under the temp dir." },
            }),
            &[]
        ),
        t(
            "simdrive_ax",
            "Read the accessibility tree of the device: elements with ref, label, role, frame, app and value.",
            json!({ "device": device_prop() }),
            &[]
        ),
        t(
            "simdrive_device_locked",
            "Report whether the device is currently locked (Lock Screen up).",
            json!({ "device": device_prop() }),
            &[]
        ),
        t(
            "simdrive_siri_set",
            "Turn Siri on or off by automating Settings (Siri pane Turn On/Off Siri button, including its confirmation dialog). Takes several seconds.",
            json!({
                "device": device_prop(),
                "enabled": { "type": "boolean", "description": "true turns Siri on, false turns it off." },
            }),
            &["enabled"]
        ),
        t(
            "simdrive_device_lean",
            "Apply the lean profile: Siri off, Background App Refresh off, Location Services off. Best effort per item; returns a per-item summary. Takes up to a minute.",
            json!({ "device": device_prop() }),
            &[]
        ),
        t(
            "simdrive_device_freeze",
            "Freeze the device at 0% CPU (stream pauses). Wake it with simdrive_device_thaw.",
            json!({ "device": device_prop() }),
            &[]
        ),
        t(
            "simdrive_device_thaw",
            "Wake a frozen device (back in under a second).",
            json!({ "device": device_prop() }),
            &[]
        ),
        t(
            "simdrive_install",
            "Install a .app bundle on the device.",
            json!({
                "device": device_prop(),
                "path": { "type": "string", "description": "Absolute path to an .app bundle." },
            }),
            &["path"]
        ),
        t(
            "simdrive_launch",
            "Launch an installed app on the device by bundle id.",
            json!({
                "device": device_prop(),
                "bundleId": { "type": "string", "description": "Bundle identifier, for example com.example.app." },
            }),
            &["bundleId"]
        ),
        t(
            "simdrive_pairs",
            "List Apple Watch / iPhone simulator pairs with their active and together state.",
            json!({}),
            &[]
        ),
        t(
            "simdrive_gate_claim",
            "Take the wheel: switch the takeover gate to human so agents pause. The gate blocks every mutating tool while set.",
            json!({ "device": device_prop() }),
            &[]
        ),
        t(
            "simdrive_gate_release",
            "Hand the gate back to agents. Only do this when the user asks, never to override a human who is driving.",
            json!({ "device": device_prop() }),
            &[]
        ),
        t(
            "simdrive_ui_elements",
            "List the interactive elements of the simdrive window itself: buttons, fields, tabs, selects, links and the device canvas. Each has an id, label, role, box and disabled flag. Use the ids with simdrive_ui_click and simdrive_ui_type.",
            json!({}),
            &[]
        ),
        t(
            "simdrive_ui_click",
            "Click an element of the simdrive window by id from simdrive_ui_elements. A glowing blue agent cursor moves to it first. Clicking the device canvas sends a touch to the device instead of a DOM click.",
            json!({
                "target": { "type": "string", "description": "Element id from simdrive_ui_elements, for example el12." },
            }),
            &["target"]
        ),
        t(
            "simdrive_ui_type",
            "Type into a text field of the simdrive window by id from simdrive_ui_elements. submit presses Enter afterwards.",
            json!({
                "target": { "type": "string", "description": "Element id of the input." },
                "text": { "type": "string", "description": "Text to enter." },
                "submit": { "type": "boolean", "description": "Press Enter after typing." },
            }),
            &["target", "text"]
        ),
        t(
            "simdrive_ui_key",
            "Send a key press to the focused element of the simdrive window, for example Enter, Escape, Tab or ArrowDown.",
            json!({
                "key": { "type": "string", "description": "KeyboardEvent.key value." },
            }),
            &["key"]
        ),
        t(
            "simdrive_ui_scroll",
            "Scroll a scrollable area of the simdrive window by dy pixels. Without a target, scrolls the area under the agent cursor.",
            json!({
                "target": { "type": "string", "description": "Optional element id whose scroll container should move." },
                "dy": { "type": "number", "description": "Pixels to scroll; positive scrolls down." },
            }),
            &["dy"]
        ),
        t(
            "simdrive_ui_toast",
            "Show a short message to the human inside simdrive.",
            json!({
                "kind": { "type": "string", "enum": ["info", "ok", "warn", "error"], "description": "Toast style." },
                "text": { "type": "string", "description": "Message text." },
            }),
            &["text"]
        ),
        t(
            "simdrive_ui_cursor",
            "Show, hide or move the blue agent cursor in simdrive.",
            json!({
                "visible": { "type": "boolean" },
                "x": { "type": "number", "description": "Window x in CSS pixels." },
                "y": { "type": "number", "description": "Window y in CSS pixels." },
            }),
            &[]
        ),
    ])
}
