//! simdrive: lightweight egui viewer + co-driver for local simbox iOS sims.
//!
//! Usage:
//!   simdrive                     GUI: home screen with all devices
//!   simdrive --device NAME       GUI: open NAME in the viewer directly
//!   simdrive --install-desktop   install icon + Desktop/app-menu entries
//!   simdrive icon [FILE|--reset] show or replace the app icon (square PNG)
//!   simdrive --uninstall-desktop remove those entries
//!   simdrive check               exit 0 = agent may drive, 10 = human took over
//!   simdrive status              print arbiter state as JSON
//!   simdrive takeover|release    set arbiter state (same as GUI buttons)
//!   simdrive mcp                 MCP server for agents over stdio

mod app;
mod mcp;

use simdrive_core::arbiter::{self, Mode};
use simdrive_core::{config, icon, simbox};
use std::path::PathBuf;

fn print_usage() {
    println!("simdrive — viewer + co-driver for simbox iOS simulators");
    println!("  simdrive [--device NAME]      open the GUI (home screen, or a device)");
    println!("  simdrive --install-desktop    install Desktop icon + app-menu entry");
    println!("  simdrive icon [FILE|--reset]  show or replace the app icon (square PNG)");
    println!("  simdrive --uninstall-desktop  remove desktop entries");
    println!("  simdrive check                exit 0 if agent may drive, 10 if human took over");
    println!("  simdrive status               arbiter state JSON");
    println!("  simdrive takeover|release     set arbiter state");
    println!("  simdrive mcp                  MCP server for agents over stdio");
}

pub fn desktop_entry(exec: &str) -> String {
    let exec_field = if exec.contains(' ') {
        let q = '"';
        format!("{q}{exec}{q}")
    } else {
        exec.to_string()
    };
    format!(
        "[Desktop Entry]
Type=Application
Name=simdrive
GenericName=iOS Simulator Viewer
Comment=Viewer and co-driver for simbox iOS simulators
Exec={exec_field}
Icon=simdrive
Terminal=false
Categories=Development;Utility;
Keywords=ios;simulator;simbox;viewer;
StartupWMClass=simdrive-desktop
StartupNotify=true
"
    )
}

fn data_home() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg);
        }
    }
    simbox::home_dir().join(".local/share")
}

fn desktop_files() -> Vec<PathBuf> {
    let data = data_home();
    let mut paths = vec![data.join("applications/simdrive.desktop")];
    paths.extend(icon::theme_icon_paths());
    paths.push(simbox::home_dir().join("Desktop/simdrive.desktop"));
    paths
}

fn install_desktop() -> Result<Vec<PathBuf>, String> {
    let exe = std::env::current_exe()
        .map_err(|e| format!("current_exe: {e}"))?
        .to_string_lossy()
        .to_string();
    let entry = desktop_entry(&exe);
    let data = data_home();
    let written: Vec<PathBuf> = desktop_files();
    let apps = data.join("applications/simdrive.desktop");
    let desktop = simbox::home_dir().join("Desktop/simdrive.desktop");
    for p in &written {
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
    }
    let cfg = config::load();
    std::fs::write(&apps, &entry).map_err(|e| format!("{}: {e}", apps.display()))?;
    icon::install_theme_icons(&cfg)?;
    std::fs::write(&desktop, &entry).map_err(|e| format!("{}: {e}", desktop.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&desktop, std::fs::Permissions::from_mode(0o755));
    }
    Ok(written)
}

fn uninstall_desktop() {
    for p in desktop_files() {
        let _ = std::fs::remove_file(&p);
        println!("removed {}", p.display());
    }
}

fn window_icon(cfg: &config::Config) -> Option<egui::IconData> {
    let png = icon::active_png(cfg);
    let img = image::load_from_memory(&png).ok()?;
    let rgba = img.to_rgba8();
    let (w, h) = (rgba.width(), rgba.height());
    Some(egui::IconData {
        rgba: rgba.into_raw(),
        width: w,
        height: h,
    })
}

fn icon_command(args: &[String]) -> Result<String, String> {
    match args.first().map(|s| s.as_str()) {
        None => Ok(icon::summary(&config::load())),
        Some("--reset") | Some("reset") => icon::reset(),
        Some("-h") | Some("--help") | Some("help") => {
            Ok("usage: simdrive icon [FILE.png | --reset]
  no args   show the active app icon
  FILE.png  use a square PNG (64-4096 px, 512x512 recommended) as the app icon
  --reset   go back to the built-in icon"
                .to_string())
        }
        Some(path) => icon::set(std::path::Path::new(path)),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        Some("check") => {
            let state = arbiter::load();
            match state.mode {
                Mode::Agent => std::process::exit(0),
                Mode::Human => {
                    eprintln!(
                        "human has taken over device {:?} (since {}); agent must pause",
                        state.device, state.updated_unix
                    );
                    std::process::exit(10);
                }
            }
        }
        Some("status") => {
            let state = arbiter::load();
            println!(
                "{}",
                serde_json::to_string_pretty(&state).unwrap_or_else(|_| "{}".into())
            );
            println!("state_file: {}", arbiter::state_path().display());
        }
        Some("takeover") => {
            let state = arbiter::load();
            arbiter::save(Mode::Human, state.device.as_deref()).expect("save state");
            println!("human driving; agents must pause ('simdrive check' exits 10)");
        }
        Some("release") => {
            let state = arbiter::load();
            arbiter::save(Mode::Agent, state.device.as_deref()).expect("save state");
            println!("agent may drive ('simdrive check' exits 0)");
        }
        Some("--install-desktop") => match install_desktop() {
            Ok(files) => {
                for f in files {
                    println!("installed {}", f.display());
                }
                println!("launch simdrive from your Desktop icon or app menu");
            }
            Err(e) => {
                eprintln!("install-desktop failed: {e}");
                std::process::exit(1);
            }
        },
        Some("icon") => match icon_command(&args[1..]) {
            Ok(msg) => println!("{msg}"),
            Err(e) => {
                eprintln!("icon: {e}");
                std::process::exit(1);
            }
        },
        Some("--uninstall-desktop") => uninstall_desktop(),
        Some("mcp") => std::process::exit(mcp::serve()),
        Some("--help" | "-h" | "help") => print_usage(),
        _ => {
            let cfg = config::load();
            let mut device: Option<String> = None;
            let mut i = 0;
            while i < args.len() {
                if args[i] == "--device" && i + 1 < args.len() {
                    device = Some(args[i + 1].clone());
                    i += 2;
                } else if args[i] == "--home" {
                    i += 1;
                } else {
                    eprintln!("unknown argument: {}", args[i]);
                    print_usage();
                    std::process::exit(2);
                }
            }
            let explicit_home = args.iter().any(|a| a == "--home");
            let initial_device = device.clone().or_else(|| {
                if cfg.attach_on_start {
                    cfg.last_device.clone()
                } else {
                    None
                }
            });
            let start_viewer = !explicit_home
                && (device.is_some() || (cfg.attach_on_start && initial_device.is_some()));
            let mut viewport = egui::ViewportBuilder::default()
                .with_inner_size([1180.0, 820.0])
                .with_min_inner_size([760.0, 520.0])
                .with_title("simdrive — iOS simulator");
            if let Some(icon) = window_icon(&cfg) {
                viewport = viewport.with_icon(icon);
            }
            let options = eframe::NativeOptions {
                viewport,
                ..Default::default()
            };
            let result = eframe::run_native(
                "simdrive",
                options,
                Box::new(move |cc| {
                    Ok(Box::new(app::SimApp::new(
                        cc.egui_ctx.clone(),
                        initial_device,
                        cfg,
                        start_viewer,
                    )))
                }),
            );
            if let Err(e) = result {
                eprintln!("simdrive failed: {e}");
                std::process::exit(1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_entry_content() {
        let s = desktop_entry("/home/u/.local/bin/simdrive");
        assert!(s.contains("Name=simdrive"));
        assert!(s.contains("Exec=/home/u/.local/bin/simdrive"));
        assert!(s.contains("Icon=simdrive"));
        let spaced = desktop_entry("/my dir/simdrive");
        assert!(spaced.contains("/my dir/simdrive"));
    }
}
