# simdrive

A lightweight Rust viewer and co-driver for [simbox](https://github.com/anshpay/simbox) iOS simulators. When an agent boots a simulated device, simdrive attaches to it as a native desktop window: you see the live screen, use the same controls the agent uses, or take over driving yourself — without a browser, webview, or Node runtime in between.

![simdrive viewer](assets/screenshots/viewer.png)

![simdrive home screen](assets/screenshots/home.png)

## Features

- **Home screen** — every simbox device at a glance (state, model, OS, uptime), host health, quick-enter any device by name or preset, create devices from the preset/model/GPU pickers, boot/stop/delete with confirmation.
- **Live viewer** — JPEG stream over the x86sim serve WebSocket (see docs/PROTOCOL.md), latest-frame-wins, identical frames deduped so static screens cost ~0 CPU and no repaints. PNG screenshot polling fallback if the stream goes silent.
- **Full control surface** — canvas touch/text/HID/wheel, AX snapshot with clickable targets, search, overlay frames and right-click long-press; CLI typing variants; coordinate swipes; pointer/trackpad; install apps (path or drag-and-drop); launch/restart; open URL; hardware buttons; FaceID/TouchID; rotate/orientation; fidelity; Duo fold; watch crown, gestures and pairing; GPU assignment; benchmark/AOT/runtime browsers; plus a generic simbox console for anything else.
- **Human takeover gate** — any human input in the GUI flips the arbiter to human mode and pauses agents; "simdrive check" exits 10 until you press Release. This is the contract that lets a human and an agent share one device safely.
- **Desktop integration** — "simdrive --install-desktop" puts an icon on your Desktop and in the app menu; embedded window icon everywhere.
- **Configurable** — ~/.config/simdrive/config.toml: stream width/fps, theme, screenshot directory, remote serve override, attach-last-device-on-start.

## Install

### Release binary (Linux x86_64)

Download simdrive-<version>-linux-x86_64.tar.gz from GitHub Releases, unpack, and either run the binary directly or use the bundled installer:

    tar xzf simdrive-<version>-linux-x86_64.tar.gz
    cd simdrive-<version>-linux-x86_64
    packaging/install.sh ./simdrive

That installs the binary to ~/.local/bin, the icon to your icon theme, and Desktop/app-menu entries. Or run "simdrive --install-desktop" yourself any time.

You also need simbox on your PATH: https://github.com/anshpay/simbox (see NOTICE — simbox is licensed separately and is not bundled here).

### From source

    cargo build --release
    ./target/release/simdrive

## Quickstart

    # one-time: check host readiness and create/boot a device (simbox)
    simbox native doctor
    simbox native create iphone18pro
    simbox native boot iphone18pro

    # then open simdrive and enter the device from the home screen
    simdrive

Or skip the CLI entirely: simdrive's home screen can create and boot devices for you.

## For agents: the takeover gate

Before driving a device, run:

    simdrive check

- exit 0 — agent mode, proceed.
- exit 10 — a human has taken over in the GUI; pause and retry later.

State lives in ~/.local/share/simdrive/state.json. Any human touch/control in the GUI flips it to human; Release (or "simdrive release") hands control back. The gate is cooperative: it enforces everything simdrive itself sends and publishes state for agents that check.

## Footprint

Measured on a Kali laptop (XFCE, Intel HD 620) against a running iPhone 18 Pro sim:

- Binary: 8.3 MB stripped
- RSS: ~70 MB on the real display (peak ~103 MB at startup)
- Idle CPU: 0 ticks over 5 s on a static screen (repaint-on-change only)

That excludes the simulator itself: simbox/x86sim uses roughly 1.4-2.8 GiB depending on preset. The point of Rust here is that the viewer adds as little as possible on top.

## Architecture

    simdrive (Rust, egui)
    |-- stream.rs    serve WebSocket IO thread: JPEG decode, frame dedupe,
    |                 latest-frame slot, touch/text/key/wheel commands
    |-- worker.rs    sequential simbox CLI thread, token-redacted output
    |-- simbox.rs    DeviceBackend trait + simbox CLI implementation
    |-- arbiter.rs   agent/human takeover state (gate file)
    |-- config.rs    TOML config
    `-- app.rs       home screen, viewer canvas, control panel, console

Threads and channels only — no async runtime. The UI repaints on frames
and events, never on a timer (except the home device list while visible).

## Development

    cargo test
    cargo clippy -- -D warnings
    cargo fmt --check

See CONTRIBUTING.md. Security notes in SECURITY.md (especially token handling).

## License

MIT — see LICENSE. simdrive is an independent client; simbox and Apple
runtimes are separate software under their own terms (see NOTICE).
