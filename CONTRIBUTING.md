# Contributing to simdrive

Thanks for helping improve simdrive. Contributions of all sizes are welcome:
bug reports, fixes, new simbox control coverage, packaging, docs, and tests.

## Development setup

You need Rust (stable, recent) and the usual egui/winit Linux build
dependencies (X11 and Wayland development libraries plus Mesa/OpenGL).
You also need simbox on your PATH to run the app against a real device:
https://github.com/anshpay/simbox

    cargo build
    cargo run
    cargo test

## Before opening a pull request

    cargo fmt --check
    cargo clippy --all-targets -- -D warnings
    cargo test

All three must pass; CI runs the same checks. Please:

- Keep the low-footprint spirit: no webview, no async runtime, minimal
  dependencies. If you add a dependency, justify it in the PR description.
- Add unit tests for parsers and argv builders (recorded simbox JSON
  fixtures are ideal; see src/simbox.rs tests).
- Never log serve tokens and never commit screenshots or logs that contain
  them. Output must pass through redact_tokens.
- Describe how you tested GUI changes (device used, steps) in the PR.

## Reporting bugs

Open a GitHub issue with: simdrive version (simdrive --help is not a version
flag; check CHANGELOG / git tag), simbox version, your OS and GPU, the
device preset you used, and the relevant lines from
~/.local/share/simdrive/simdrive.log with tokens redacted.

## Code style

Standard rustfmt formatting. Small focused modules: simbox.rs (CLI
backend), stream.rs (serve WebSocket), worker.rs (CLI thread), arbiter.rs
(agent/human gate), config.rs (TOML config), app.rs (UI). The device
backend is a trait (DeviceBackend) — new backends (cloud, physical
devices) should implement it rather than adding special cases to the UI.
