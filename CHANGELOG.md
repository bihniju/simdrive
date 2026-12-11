# Changelog

All notable changes to simdrive are documented here. The format follows
Keep a Changelog; versions follow Semantic Versioning.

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
