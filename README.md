# simdrive

A lightweight Rust co-driver for [simbox](https://github.com/anshpay/simbox) iOS simulators. When an agent boots a simulated device, simdrive attaches to it as a native desktop window: you watch the live screen, use the same controls the agent uses, or take over driving yourself.

Rust does the streaming, device control and gate. The UI is a SolidJS app rendered in the platform webview, so it can look and feel like a modern desktop tool without shipping a browser.

![simdrive viewer](assets/screenshots/viewer.png)

![simdrive home screen](assets/screenshots/home.png)

## Why

Agents can boot and drive simulators, but you cannot see what they are doing, and you cannot grab the wheel when they get stuck. simdrive is the missing window: live frames, the full simbox control surface, and a takeover gate that agents respect.

- **Lower than Electron, not tiny** — ~250 MB PSS with a live 896x1948 stream and 0% idle CPU on a static screen. WebKitGTK alone costs ~160 MB here; no Electron, no Node at runtime.
- **Honest gate** — any human input flips the arbiter to `human`; `simdrive check` exits 10 so agents pause. Release hands it back.
- **One device at a time** — the home screen lists every simulator; entering one attaches the stream and the inspector to it.

## Features

**Home**
- Every simbox device with state, model, OS, and a live status dot.
- Live per-device thumbnails (cached screenshots) and instant search across the rail and the grid.
- Enter a running device, or boot a stopped one and enter it when it is ready.
- Create simulators from preset, model and GPU pickers; delete with confirmation.
- Drag a `.app` bundle onto a device card (or the viewer) to install it.
- Host card: `simbox native serve status`, memory, start/stop serve, control link.

**Viewer**
- JPEG stream over the x86sim serve WebSocket (`docs/PROTOCOL.md`), latest-frame-wins, identical frames dropped so a static screen costs no repaints.
- Optional H.264 path through WebCodecs when WebKit supports it; it falls back to JPEG automatically on decoder failure.
- Stream quality presets (Eco 540px/10fps, Balanced 900px/20fps, High 1200px/30fps) from the top-bar gauge, applied live.
- The stream pauses while the window is hidden and resumes on return, so a minimized simdrive costs no decode time.
- Session recording: the record button captures the canvas to WebM/MP4 (MediaRecorder) and saves it to your screenshot directory or `~/Videos/simdrive`.
- Canvas input: touch down/move/up, text, HID keys, wheel — normalized coordinates, so it works at any window size.
- AX snapshot rendered as an overlay on the canvas; every element in the inspector is clickable.
- Live FPS and resolution in the top bar; it says `idle` when frames stop rather than lying with a stale number.
- Session log drawer with token-redacted lines from the stream and the simbox worker.

**Inspector**
- **Controls** — home/lock/rotate, screenshots, AX snapshot, directional and coordinate swipes, long press, tap by AX ref, text with clear/submit, Face ID pass/fail, orientation, fidelity, trackpad mode, Duo fold posture and angle, watch crown.
- **Apps** — launch, relaunch, install a `.app`, open a URL.
- **AX** — snapshot, filter by label/role/app, overlay toggle, tap any element.
- **Watch** — pair a Watch simulator with an iPhone, activate a pair, toggle `together`, unpair; the list refreshes after every change.
- **System** — boot/enter/stop/delete, serve controls, GPU selection, benchmark, AOT/runtime status, Xcode path, and a raw `simbox` console.
- **Console** — output from serve, host info and diagnostics, newest first.

**Agents**
- `simdrive mcp` is a Model Context Protocol server over stdio: device tools plus `ui.*` tools that operate the simdrive window itself.
- A visible blue agent cursor moves to each target, clicks with a ripple, and dims when a human takes the gate.
- The same takeover gate applies: mutating calls return `HUMAN_DRIVING` while a human is driving.
- See [docs/MCP.md](docs/MCP.md) for the tool list and client configuration.

**Works with your app**
- Expo / React Native dev loop on Linux: EAS dev-client simulator builds, Metro networking from the sim, .app/.ipa installs — see [docs/EXPO.md](docs/EXPO.md).

**Desktop**
- `simdrive --install-desktop` (or the button in the app) adds a Desktop icon and app-menu entry.
- Replace the app icon with any square PNG: `simdrive icon my-icon.png` (or set `icon = "..."` in `config.toml`); `simdrive icon --reset` restores the built-in one.
- Settings: stream width/FPS, dark/light/system theme, screenshot directory, remote serve host and token, attach-last-device-on-start.
- Shortcuts: `Ctrl+1` home, `Ctrl+2` re-enter current device, `F5` AX snapshot, `Esc` closes dialogs.

## Install

### Release binary (Linux x86_64)

Download `simdrive-<version>-linux-x86_64.tar.gz` from GitHub Releases, unpack, then either run the binary or use the installer:

    tar xzf simdrive-<version>-linux-x86_64.tar.gz
    cd simdrive-<version>-linux-x86_64
    packaging/install.sh

That installs `simdrive-desktop` and the `simdrive` CLI to `~/.local/bin`, the icon to your icon theme, and Desktop/app-menu entries. Swap the icon any time with `simdrive icon <square.png>` or `simdrive icon --reset`.

An AppImage build (system libraries bundled) is attached to each GitHub release when available; build your own from the release binaries with `packaging/build-appimage.sh`.

You also need simbox on your PATH: https://github.com/anshpay/simbox (see NOTICE — simbox is licensed separately and is not bundled here).

New to all of this? Follow [docs/GETTING-STARTED.md](docs/GETTING-STARTED.md) end to end, and run `packaging/doctor.sh` to check your machine (RAM, disk, simbox, display) before building.

### From source

Requirements: Rust stable, Bun (or Node 20+), and the WebKitGTK/GTK development packages (`libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libsoup-3.0-dev`, `libjavascriptcoregtk-4.1-dev`).

    bun install --cwd apps/desktop
    bun run --cwd apps/desktop build
    cargo build --release --manifest-path apps/desktop/src-tauri/Cargo.toml
    ./apps/desktop/src-tauri/target/release/simdrive-desktop

The frontend is embedded into the binary at compile time, so rebuild the frontend before `cargo build` when you change it.

### CLI

The `simdrive` binary in the repository root is the headless CLI (gate, screenshot, actions) that agents use:

    cargo build --release        # target/release/simdrive

## Quickstart

    # one-time: verify your machine, create and boot a device (simbox)
    packaging/doctor.sh
    simbox doctor
    simbox native presets
    simbox native create iphone18pro --preset <alias from presets>
    simbox native boot iphone18pro

    # open the desktop app and enter the device
    simdrive-desktop

Or skip the CLI entirely: the home screen creates and boots devices for you.

## For agents: the takeover gate

Before driving a device, run:

    simdrive check

- exit 0 — agent mode, proceed.
- exit 10 — a human has taken over in the GUI; pause and retry later.

State lives in `~/.local/share/simdrive/state.json`. Any human touch or control in the GUI flips it to human; Release (or `simdrive release`) hands control back. The gate is cooperative: it publishes state for agents that check, and simdrive's own worker respects it.

## Why not just use the browser?

x86sim serve ships a web UI, and it works for a quick peek. simdrive is the daily-driver window: ~265 MB PSS measured (a browser tab carrying a video stream pays for a whole browser around it), a stream that pauses cleanly when hidden instead of fighting background throttling, tokens that never enter a page URL or log, an enforceable human-takeover gate agents must obey, and native workflows (drag-and-drop .app installs, cached thumbnails, session recording). Honest trade-offs and every optimization are in [docs/PERFORMANCE.md](docs/PERFORMANCE.md).

## Footprint

Measured on a Kali laptop (XFCE, Intel HD 620, 7 GB RAM) against a running iPhone 18 Pro simulator at 896x1948. The numbers are PSS, which splits shared pages between processes; summing RSS overcounts the same pages.

| Process | PSS |
|---|---|
| `simdrive-desktop` (Rust + WebKit UI process) | ~87 MB |
| WebKit web process (Solid UI and canvas) | ~150 MB |
| WebKit network process | ~28 MB |
| **Total** | **~265 MB** |

Most of that is WebKit's floor, not simdrive: a blank WebKitGTK 2.52 window on this machine measures ~160 MB PSS (73 MB UI process, 70 MB web process, 19 MB network). The app adds roughly 50–100 MB for the Solid UI, the canvas and the frame pipeline.

The project gate was originally 200 MB. After measuring the WebKit floor it was revised to 300 MB: a webview cannot meet 200 MB on this machine, and the Solid UI was an explicit product choice.

- Lean mode: `JSC_useJIT=0` brings the same window to ~215–240 MB; the UI is light enough that the difference is hard to notice.
- Binary: ~10 MB stripped, with the frontend embedded.
- Idle CPU: 0 ticks over 5 s on a static screen.
- The earlier egui shell was ~70 MB total; the webview buys the UI quality at roughly 2–3x the RAM.

That excludes the simulator itself: simbox/x86sim uses roughly 1.4–2.8 GiB depending on preset.

## Architecture

    apps/desktop            SolidJS UI (Vite, no framework runtime beyond Solid)
    |-- src/lib/api.ts      typed Tauri invoke/listen, retry helper
    |-- src/lib/actions.ts  device lifecycle, stream attach, gate, config
    |-- src/lib/store.ts    one reactive store: view, devices, frames, log
    |-- src/lib/agent.ts    MCP ui.* operations, the agent cursor, element registry
    |-- src/components      Rail, TopBar, Home, Viewer, Inspector, AgentCursor, Dialogs
    `-- src/styles.css      design tokens + layout

    apps/desktop/src-tauri  Rust shell
    |-- main.rs             commands, stream proxy, custom stream:// protocol,
    |                       worker wiring, desktop entry installer
    |-- bridge.rs           control socket: device tools + ui.* forwarding
    `-- tauri.conf.json     window, embedded frontend, CSP

    core/                   shared, UI-agnostic
    |-- stream.rs           serve WebSocket client: JPEG frames, touch/text/
    |                       key/wheel, latest-frame slot, keyframe requests
    |-- worker.rs           sequential simbox CLI worker, token-redacted output
    |-- simbox.rs           DeviceBackend trait + simbox CLI implementation
    |-- arbiter.rs          agent/human takeover state (gate file)
    |-- control.rs          Unix-socket protocol shared with `simdrive mcp`
    `-- config.rs           TOML config

Two processes share one window: the Rust side owns the WebSocket and keeps only the newest JPEG; the frontend loads frames from `stream://localhost/latest.jpg` (a Tauri protocol, so WebKit never sees a mixed-content `ws://` URL) and draws them to a canvas. Tokens stay in Rust and never reach the frontend.

## Development

    cd apps/desktop && bun run dev      # Vite dev server with HMR
    cargo build --release --manifest-path apps/desktop/src-tauri/Cargo.toml

    cargo test
    cargo clippy --all-targets -- -D warnings
    cargo fmt --check

    # MCP server (needs the desktop app running for device and UI tools)
    simdrive mcp

See CONTRIBUTING.md. Security notes in SECURITY.md (especially token handling).

## Documentation

- [docs/GETTING-STARTED.md](docs/GETTING-STARTED.md) — zero to a live simulator window, sized for an 8 GB laptop.
- [docs/EXPO.md](docs/EXPO.md) — Expo/React Native: EAS builds, Metro, installs, IPAs.
- [docs/PERFORMANCE.md](docs/PERFORMANCE.md) — why native beats browser control, measured footprint, tuning knobs.
- [docs/TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md) — every failure we actually hit, and the fix.
- [docs/SETTINGS.md](docs/SETTINGS.md) — every setting: simdrive config, simbox presets/GPU/fidelity/serve, env vars, file locations, recommended 8 GB profile.
- [docs/MCP.md](docs/MCP.md) — the `simdrive mcp` server and agent cursor.
- [docs/PROTOCOL.md](docs/PROTOCOL.md) — the x86sim serve wire protocol simdrive speaks.
- [docs/UI.md](docs/UI.md) — UI design system and status.

## License

MIT — see LICENSE. simdrive is an independent client; simbox and Apple runtimes are separate software under their own terms (see NOTICE).