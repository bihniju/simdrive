# simdrive

A lightweight Rust viewer and co-driver for local simbox iOS simulators.
When an agent boots a simbox device, simdrive attaches to it as a native
desktop window: you see the live screen, drive it yourself, or take over
from the agent. No browser, no webview, no Node runtime.

    simdrive                                # GUI: attach to a running device
    simdrive --device iphone18pro           # GUI: attach to a specific device
    simdrive check                          # exit 0 = agent may drive, 10 = human took over
    simdrive status                         # arbiter state as JSON
    simdrive takeover | release             # set arbiter state

## Build and run

    cargo build --release
    ./target/release/simdrive

Requires the simbox binary on PATH (the GUI talks to it) and a Linux
X11/Wayland session. Binary is a single stripped executable (~8 MB).

## How it works

- Stream: the x86sim serve WebSocket in JPEG mode
  (ws://HOST/ws/DEVICE_ID?codec=jpeg&w=900&q=1&fps=20&t=CONTROL_TOKEN;
  14-byte header, kind 2 = JPEG payload; JSON hello/state; client commands
  touch/text/key/wheel/key-frame). Token and host are read from
  "simbox native serve status --json"; if serve is not running simdrive
  starts it. Identical JPEG frames are hash-deduped, so a static screen
  costs ~0 CPU and no repaints.
- Controls: the panel mirrors the simbox native verbs — devices/boot/stop,
  AX snapshot with clickable targets, tap-by-target, type, swipe, hardware
  buttons, launch, open-url, FaceID match/nomatch, rotate, screenshot save.
  Canvas input goes over the WebSocket (touch down/move/up, text, HID keys,
  wheel) at sub-frame latency.
- Fallback: if the stream goes silent for over 8 s, simdrive polls
  "simbox native screenshot --scale 2" and shows a PNG polling (degraded)
  badge.

## Co-drive gate (for agents)

State lives in ~/.local/share/simdrive/state.json (mode: agent | human).
Before driving a device, an agent should run:

    simdrive check

Exit 0: proceed. Exit 10: a human has taken over in the GUI — pause and
wait until it exits 0 again. Any human input in the GUI (canvas touch or a
control-panel action) flips the gate to human; the Release button (or
"simdrive release") hands control back. The gate is cooperative: it
enforces everything simdrive itself sends and publishes state for agents
that check. Direct simbox CLI calls from a non-checking agent bypass it.

## Measured footprint (this machine)

- Binary: 8.3 MB stripped, fat LTO.
- RSS on the real display (Intel HD 620): ~70 MB; peak (VmHWM) ~103 MB.
  Under Xvfb software rendering it was ~120 MB. Budget was <=80 MB RSS.
- Idle CPU: 0 ticks over 5 s on a static screen (repaint-on-change only).
- This excludes the simulator itself: simbox/x86sim uses ~1.4-2.8 GiB
  depending on preset. Rust makes the viewer cheap, not the sim.

## Layout

- src/main.rs — CLI gate subcommands + GUI launch
- src/app.rs — egui UI: canvas, takeover, control panel
- src/stream.rs — serve WebSocket IO thread, JPEG decode, latest-frame slot
- src/simbox.rs — simbox CLI backend (argv builders, JSON parsing)
- src/worker.rs — CLI worker thread (actions off the UI thread)
- src/arbiter.rs — agent/human mode state file

## Status / known limits

- simbox-native iPhone-class devices only (no iPhone Duo dual display).
- Limrun cloud and physical-iPhone (WebDriverAgent) backends are future
  implementations of the DeviceBackend trait in src/simbox.rs.
- Video is JPEG at 20 fps request; H.264 would need a decoder crate.
- cargo test: 10 unit tests (frame header, latest-slot, serve-status
  parsing, argv shapes, arbiter round-trip, coordinate mapping, HID map).
