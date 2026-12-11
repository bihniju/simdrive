//! simdrive: lightweight egui viewer + co-driver for local simbox iOS sims.
//!
//! Usage:
//!   simdrive                     GUI (attach to a running simbox device)
//!   simdrive --device NAME       GUI attached to a specific device
//!   simdrive check               exit 0 = agent may drive, 10 = human took over
//!   simdrive status              print arbiter state as JSON
//!   simdrive takeover|release    set arbiter state (same as GUI buttons)

mod app;
mod arbiter;
mod simbox;
mod stream;
mod worker;

use arbiter::Mode;

fn print_usage() {
    println!("simdrive — viewer + co-driver for simbox iOS simulators");
    println!("  simdrive [--device NAME]   open the GUI");
    println!("  simdrive check             exit 0 if agent may drive, 10 if human took over");
    println!("  simdrive status            arbiter state JSON");
    println!("  simdrive takeover|release  set arbiter state");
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
        Some("--help" | "-h" | "help") => print_usage(),
        _ => {
            let mut device: Option<String> = None;
            let mut i = 0;
            while i < args.len() {
                if args[i] == "--device" && i + 1 < args.len() {
                    device = Some(args[i + 1].clone());
                    i += 2;
                } else {
                    eprintln!("unknown argument: {}", args[i]);
                    print_usage();
                    std::process::exit(2);
                }
            }
            let options = eframe::NativeOptions {
                viewport: egui::ViewportBuilder::default()
                    .with_inner_size([1180.0, 820.0])
                    .with_min_inner_size([760.0, 520.0])
                    .with_title("simdrive — iOS simulator"),
                ..Default::default()
            };
            let result = eframe::run_native(
                "simdrive",
                options,
                Box::new(move |cc| Ok(Box::new(app::SimApp::new(cc.egui_ctx.clone(), device)))),
            );
            if let Err(e) = result {
                eprintln!("simdrive failed: {e}");
                std::process::exit(1);
            }
        }
    }
}
