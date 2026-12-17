//! simdrive-core: UI-independent logic shared by the egui shell, the Tauri
//! desktop app, and the CLI gate commands.
//!
//! - simbox: CLI backend (devices, inputs, AX snapshots, serve info)
//! - stream: x86sim serve WebSocket client (JPEG frames, touch commands)
//! - worker: sequential CLI action thread with typed events
//! - arbiter: agent/human takeover gate (state file + CLI contract)
//! - config: TOML user configuration
//! - icon: built-in and user-replaceable app icon

pub mod arbiter;
pub mod config;
pub mod control;
pub mod icon;
pub mod simbox;
pub mod stream;
pub mod worker;
