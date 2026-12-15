# MCP server: let agents drive simdrive

`simdrive mcp` is a [Model Context Protocol](https://modelcontextprotocol.io)
server over stdio. It lets a coding agent list simulators, drive a device, and
operate the simdrive window itself through a visible blue agent cursor.

    simdrive mcp

MCP configuration (OpenCode example):

    {
      "mcp": {
        "simdrive": {
          "type": "local",
          "command": ["simdrive", "mcp"],
          "enabled": true
        }
      }
    }

Claude Desktop and other clients use the same command/args shape:

    {
      "mcpServers": {
        "simdrive": { "command": "simdrive", "args": ["mcp"] }
      }
    }

The server logs to stderr only; stdout carries JSON-RPC.

## The takeover gate

Every mutating tool is gated. While a human is driving (`simdrive check`
exits 10), mutating calls return:

    HUMAN_DRIVING: a human is driving; wait or use simdrive_gate_release

Read-only calls (status, device list, AX snapshot, screenshot, pair list) stay
available. The agent cursor dims to gray while the gate is human. An agent
must not release the gate to override a human unless the user asks it to.

## Tools

| Tool | What it does |
| --- | --- |
| `simdrive_status` | gate, open device, desktop reachability |
| `simdrive_devices` | simbox devices with model, OS, state |
| `simdrive_device_enter` | open a device in the viewer |
| `simdrive_device_leave` | back to the simulator list |
| `simdrive_device_boot` / `_stop` | lifecycle |
| `simdrive_tap` | touch down/up at normalized (0..1) coordinates |
| `simdrive_tap_ax` | tap an AX element by ref |
| `simdrive_type` | type text, optionally into an AX ref, clear, submit |
| `simdrive_swipe` | swipe by direction or device-pixel coordinates |
| `simdrive_button` | hardware button (home, lock, ...) |
| `simdrive_screenshot` | save a PNG and return its path |
| `simdrive_ax` | accessibility tree of the device |
| `simdrive_install` | install a `.app` bundle |
| `simdrive_launch` | launch an app by bundle id |
| `simdrive_pairs` | watch/phone pairs |
| `simdrive_gate_claim` / `_release` | set the takeover gate |
| `simdrive_ui_elements` | interactive elements of the simdrive window |
| `simdrive_ui_click` | click one by id (canvas clicks become device touches) |
| `simdrive_ui_type` | type into a field by id |
| `simdrive_ui_key` | key press to the focused element |
| `simdrive_ui_scroll` | scroll a scrollable area |
| `simdrive_ui_toast` | show a message to the human |
| `simdrive_ui_cursor` | show, hide or move the agent cursor |

Typical loop:

1. `simdrive_status` - is a device open, who is driving?
2. `simdrive_devices` - pick one; `simdrive_device_enter`.
3. `simdrive_ax` - read the screen; `simdrive_tap_ax` to interact.
4. For the app itself, `simdrive_ui_elements` then `simdrive_ui_click`.

## How it works

- `simdrive mcp` (the CLI binary) connects to the desktop app over a Unix
  socket: `$XDG_RUNTIME_DIR/simdrive/control.sock` (fallback: a per-user file
  in the temp directory).
- The desktop app serves that socket from a background thread. Device tools
  run directly against `simbox` there; UI tools are forwarded to the
  frontend, which animates the cursor, performs the DOM action, and returns
  the result.
- Without the desktop app, the server still answers `simdrive_status`,
  the gate tools, `simdrive_devices` and `simdrive_pairs` directly.
- Tokens and serve URLs never cross the MCP boundary.