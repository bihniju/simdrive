fn main() {
    // The frontend is embedded at compile time; rebuild when dist/ changes.
    println!("cargo:rerun-if-changed=../dist");
    println!("cargo:rerun-if-changed=tauri.conf.json");
    tauri_build::build()
}
