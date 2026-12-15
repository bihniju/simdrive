# Changelog

All notable changes to simdrive are documented here. The format follows
Keep a Changelog; versions follow Semantic Versioning.

## [0.3.2] - 2026-12-15

### Added
- State-aware Lock button: shows Unlock while the device is locked, reads the lock flag from the AX snapshot, follows snapshot events, and polls until the state flips after your own click. Unlock sends Home.
- simdrive_device_locked MCP tool.

### Changed
- Top bar hides stream stats at narrow widths so the device title keeps its full width.

## [0.3.1] - 2026-12-15

### Added
- Stream quality popover (Eco/Balanced/High width+fps presets), applied live with reconnect.
- Session recording to WebM/MP4 (canvas capture, 30 fps, 4 Mbps) via a save_recording backend command.
- packaging/build-appimage.sh: self-contained AppImage builds (CLI dispatch for mcp/check/status included).

### Changed
- The stream disconnects while the window is hidden and resumes on return (pause-on-hidden).

## [0.3.0] - 2026-12-15

### Added
- simdrive mcp: Model Context Protocol server over stdio with device, gate and ui.* tools, forwarded to the desktop app over a Unix control socket.
- Visible blue agent cursor (own virtual pointer, click ripple, dims while a human holds the gate; canvas clicks become device touches).
- Drag-and-drop .app install onto device cards or the viewer.
- Watch pairing inspector tab (pair, activate, together, unpair) with structured pair events.
- Live per-device thumbnails and device search on Home and the rail.
- H.264 streaming via WebCodecs (avcC description, length-prefixed samples, monotonic timestamps) with automatic JPEG fallback.
- Command palette (Ctrl+K), clickable device switcher, resizable session-log drawer with error filter/badge/copy.

## [0.2.0] - 2026-12-11

### Added
- Home screen: live device list with state, quick-enter any device by name
  or preset, create-device form (preset/model/GPU pickers), delete with
  confirmation, host health panel.
- Full simbox control surface: install app (path or drag-and-drop), launch
  --terminate, long-press, CLI typing variants, coordinate swipes, pointer
  and trackpad controls, orientation, fidelity, Duo fold, watch crown,
  gestures and pairing, GPU assignment, benchmark/AOT/runtime browsers,
  Xcode setup, and a generic simbox console runner.
- Accessibility overlay: draw AX element frames on the canvas, element
  search/filter, right-click long-press.
- Desktop integration: simdrive --install-desktop installs the app icon
  plus Desktop and app-menu entries; embedded window icon.
- Configuration file (~/.config/simdrive/config.toml): stream
  width/fps/quality, theme, screenshot directory, remote serve override,
  attach-last-device-on-start. Settings UI on the home screen.
- File logging, error toasts, keyboard shortcuts (Ctrl+1/Ctrl+2, F5).
- Serve tokens are redacted in all logs and UI output.

### Changed
- The GUI now opens on the home screen by default (--device or
  attach_on_start still opens the viewer directly).

## [0.1.0] - 2026-12-11

### Added
- Initial release: egui viewer attaching to a running simbox device,
  live JPEG stream over the x86sim serve WebSocket, canvas touch/text/HID
  input, human-takeover arbiter with CLI gate (simdrive check), basic
  control panel (snapshot, type, swipe, buttons, launch, open-url,
  FaceID, rotate, screenshot), PNG polling fallback.
