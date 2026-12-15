# Contributing to simdrive

Thanks for helping improve simdrive. Contributions of all sizes are welcome:
bug reports, fixes, new simbox control coverage, packaging, docs, and tests.

## Development setup

You need Rust (stable, recent), Bun (or Node 20+), and the
WebKitGTK/GTK development packages (libwebkit2gtk-4.1-dev, libgtk-3-dev,
libsoup-3.0-dev, libjavascriptcoregtk-4.1-dev). You also need simbox on
your PATH to run the app against a real device:
https://github.com/anshpay/simbox

    bun install --cwd apps/desktop
    bun run --cwd apps/desktop build
    cargo build --release --manifest-path apps/desktop/src-tauri/Cargo.toml
    cargo build --release
    cargo test

The frontend is embedded at compile time, so rebuild it (bun run build)
before every desktop cargo build. Run packaging/doctor.sh to sanity
check a machine before debugging environment issues.

## Before opening a pull request

    cargo fmt --check                                                     # root + core
    cargo clippy --all-targets -- -D warnings                            # root + core
    cargo test                                                           # core unit tests
    cargo clippy --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets -- -D warnings
    bunx tsc --noEmit --prefix apps/desktop 2>/dev/null || (cd apps/desktop && bunx tsc --noEmit)

All three must pass; CI runs the same checks. Please:

- Keep the low-footprint spirit: the webview is a deliberate, measured
  trade-off (see docs/PERFORMANCE.md), but stay dependency-light and
  justify any new dependency in the PR description. Memory regressions
  need before/after PSS numbers.
- Add unit tests for parsers and argv builders (recorded simbox JSON
  fixtures are ideal; see core/src/simbox.rs tests).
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
