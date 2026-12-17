//! App icon resolution: built-in artwork or a user-chosen replacement.
//!
//! The built-in 512x512 PNG is compiled into the binaries. A custom icon can
//! be configured two ways:
//!   * `simdrive icon <file.png>` copies the file to
//!     `~/.local/share/simdrive/icon.png`, saves `icon = "..."` in the
//!     config, and refreshes the installed theme icons;
//!   * or set `icon = "/path/to/icon.png"` by hand in config.toml.
//!
//! Both the Tauri window and the egui window read `active_png` at startup, so
//! the window/taskbar icon follows the configured file. When the configured
//! file is missing or invalid, the built-in icon is used.

use crate::config::{self, Config};
use std::path::{Path, PathBuf};

/// Built-in 512x512 PNG, compiled into the binaries.
pub const DEFAULT_PNG: &[u8] = include_bytes!("../../assets/icons/simdrive.png");
/// Built-in SVG icon (the same artwork, usable in the scalable theme slot).
pub const DEFAULT_SVG: &str = include_str!("../../assets/icons/simdrive.svg");

/// XDG data home (`~/.local/share` unless XDG_DATA_HOME is set).
pub fn data_home() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg);
        }
    }
    crate::simbox::home_dir().join(".local/share")
}

/// Canonical location of the icon chosen with `simdrive icon <file>`.
pub fn custom_icon_path() -> PathBuf {
    data_home().join("simdrive/icon.png")
}

/// Sizes written into the hicolor theme so panels/launchers pick a crisp icon.
pub const THEME_SIZES: [u32; 6] = [32, 48, 64, 128, 256, 512];

/// Every hicolor icon path simdrive installs (one PNG per size + scalable SVG).
pub fn theme_icon_paths() -> Vec<PathBuf> {
    let data = data_home();
    let mut paths: Vec<PathBuf> = THEME_SIZES
        .iter()
        .map(|s| data.join(format!("icons/hicolor/{s}x{s}/apps/simdrive.png")))
        .collect();
    paths.push(data.join("icons/hicolor/scalable/apps/simdrive.svg"));
    paths
}

/// Expand a leading `~/` so config files can say `icon = "~/my.png"`.
fn expand_tilde(path: &str) -> PathBuf {
    if let Some(rest) = path.strip_prefix("~/") {
        return crate::simbox::home_dir().join(rest);
    }
    if path == "~" {
        return crate::simbox::home_dir();
    }
    PathBuf::from(path)
}

/// Validate an icon file: a square PNG between 64 and 4096 px per side.
pub fn validate_png(bytes: &[u8]) -> Result<(u32, u32), String> {
    match image::guess_format(bytes) {
        Ok(image::ImageFormat::Png) => {}
        Ok(_) => return Err("icon must be a PNG file (got another image format)".into()),
        Err(_) => return Err("icon is not a readable image file".into()),
    }
    let img =
        image::load_from_memory(bytes).map_err(|e| format!("icon could not be decoded: {e}"))?;
    let (w, h) = (img.width(), img.height());
    if w != h {
        return Err(format!("icon must be square (got {w}x{h})"));
    }
    if w < 64 || w > 4096 {
        return Err(format!("icon must be 64–4096 px per side (got {w}x{h})"));
    }
    Ok((w, h))
}

/// The PNG bytes for the active icon: the configured custom file if set and
/// still valid, otherwise the built-in artwork.
pub fn active_png(cfg: &Config) -> Vec<u8> {
    if let Some(path) = cfg.icon.as_deref().map(str::trim) {
        if !path.is_empty() {
            if let Ok(bytes) = std::fs::read(expand_tilde(path)) {
                if validate_png(&bytes).is_ok() {
                    return bytes;
                }
            }
        }
    }
    DEFAULT_PNG.to_vec()
}

/// Whether the active icon comes from a configured file.
pub fn is_custom(cfg: &Config) -> bool {
    active_png(cfg) != DEFAULT_PNG
}

/// Human-readable summary for `simdrive icon`.
pub fn summary(cfg: &Config) -> String {
    let png = active_png(cfg);
    let dims = validate_png(&png)
        .map(|(w, h)| format!("{w}×{h}"))
        .unwrap_or_else(|_| "unknown size".into());
    if png == DEFAULT_PNG {
        if let Some(path) = cfg.icon.as_deref().map(str::trim).filter(|p| !p.is_empty()) {
            return format!(
                "icon = \"{path}\" (unreadable or invalid; using built-in {dims} icon)"
            );
        }
        return format!("built-in icon ({dims})");
    }
    let path = cfg.icon.as_deref().map(str::trim).unwrap_or("?");
    format!("custom icon: {path} ({dims})")
}

/// SVG wrapper around a PNG so the scalable icon-theme slot shows the same
/// artwork as the PNG slot.
pub fn svg_for(png: &[u8]) -> String {
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"512\" height=\"512\" viewBox=\"0 0 512 512\"><title>simdrive</title><image width=\"512\" height=\"512\" href=\"data:image/png;base64,{}\"/></svg>\n",
        base64(png)
    )
}

/// SVG bytes for the active icon: the built-in vector or a wrapper around
/// the custom PNG.
pub fn active_svg(cfg: &Config) -> String {
    let png = active_png(cfg);
    if png == DEFAULT_PNG {
        DEFAULT_SVG.to_string()
    } else {
        svg_for(&png)
    }
}

/// Write the active icon into the hicolor theme (what desktop entries and
/// launchers read) at every size in `THEME_SIZES`, plus the scalable SVG.
/// Returns the paths written.
pub fn install_theme_icons(cfg: &Config) -> Result<Vec<PathBuf>, String> {
    let png = active_png(cfg);
    let img = image::load_from_memory(&png)
        .map_err(|e| format!("icon could not be decoded: {e}"))?
        .to_rgba8();
    let data = data_home();
    let mut written = Vec::new();
    for size in THEME_SIZES {
        let path = data.join(format!("icons/hicolor/{size}x{size}/apps/simdrive.png"));
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        let resized = if img.width() == size && img.height() == size {
            img.clone()
        } else {
            image::imageops::resize(&img, size, size, image::imageops::FilterType::Lanczos3)
        };
        let mut buf = Vec::new();
        image::DynamicImage::ImageRgba8(resized)
            .write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
            .map_err(|e| format!("encoding {size}px icon: {e}"))?;
        std::fs::write(&path, &buf).map_err(|e| format!("{}: {e}", path.display()))?;
        written.push(path);
    }
    let svg_path = data.join("icons/hicolor/scalable/apps/simdrive.svg");
    if let Some(parent) = svg_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    std::fs::write(&svg_path, active_svg(cfg))
        .map_err(|e| format!("{}: {e}", svg_path.display()))?;
    written.push(svg_path);
    // A stale GTK icon cache hides newly written icons from some launchers.
    let cache = data.join("icons/hicolor/icon-theme.cache");
    if cache.is_file() {
        let _ = std::fs::remove_file(&cache);
    }
    Ok(written)
}

/// `simdrive icon <file>`: validate, copy to the canonical location, save
/// the config, and refresh installed theme icons when the desktop entry is
/// present.
pub fn set(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let (w, h) = validate_png(&bytes)?;
    let dest = custom_icon_path();
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    std::fs::write(&dest, &bytes).map_err(|e| format!("{}: {e}", dest.display()))?;
    let mut cfg = config::load();
    cfg.icon = Some(dest.to_string_lossy().into_owned());
    config::save(&cfg).map_err(|e| format!("saving config: {e}"))?;
    let refreshed = refresh_installed(&cfg);
    let mut msg = format!("icon set: {} ({w}×{h})", dest.display());
    if refreshed {
        msg.push_str("\ninstalled theme icons updated; relaunch simdrive to use it");
    } else {
        msg.push_str(
            "\nrun `simdrive --install-desktop` (or packaging/install.sh) to update the desktop entry",
        );
    }
    Ok(msg)
}

/// `simdrive icon --reset`: back to the built-in icon.
pub fn reset() -> Result<String, String> {
    let mut cfg = config::load();
    cfg.icon = None;
    config::save(&cfg).map_err(|e| format!("saving config: {e}"))?;
    let _ = std::fs::remove_file(custom_icon_path());
    let refreshed = refresh_installed(&cfg);
    let mut msg = "restored the built-in icon".to_string();
    if refreshed {
        msg.push_str("; installed theme icons updated; relaunch simdrive to use it");
    }
    Ok(msg)
}

/// Refresh the installed hicolor icons if the app menu entry exists.
fn refresh_installed(cfg: &Config) -> bool {
    let entry = data_home().join("applications/simdrive.desktop");
    if entry.is_file() && install_theme_icons(cfg).is_ok() {
        let desktop_entry = crate::simbox::home_dir().join("Desktop/simdrive.desktop");
        if desktop_entry.is_file() {
            // Desktop copies point at the same Icon=simdrive name.
            let _ = std::fs::copy(&entry, &desktop_entry);
        }
        return true;
    }
    false
}

fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b1 = chunk[0] as u32;
        let b2 = *chunk.get(1).unwrap_or(&0) as u32;
        let b3 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b1 << 16) | (b2 << 8) | b3;
        out.push(T[((n >> 18) & 63) as usize] as char);
        out.push(T[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            T[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            T[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let img = image::RgbaImage::from_pixel(w, h, image::Rgba([10, 20, 30, 255]));
        let mut out = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut out, image::ImageFormat::Png)
            .unwrap();
        out.into_inner()
    }

    #[test]
    fn builtin_icon_is_square_png() {
        assert_eq!(validate_png(DEFAULT_PNG).unwrap(), (512, 512));
        assert!(DEFAULT_SVG.contains("<svg"));
    }

    #[test]
    fn validate_rejects_bad_icons() {
        assert_eq!(validate_png(&png(64, 64)).unwrap(), (64, 64));
        assert!(validate_png(&png(128, 64)).unwrap_err().contains("square"));
        assert!(validate_png(&png(32, 32)).unwrap_err().contains("64"));
        assert!(validate_png(b"not an image").is_err());
        assert!(validate_png(b"\x89GIF89a").is_err());
    }

    #[test]
    fn base64_matches_rfc4648_vectors() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn custom_icon_wins_when_valid() {
        let dir = std::env::temp_dir().join(format!("simdrive-icon-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("custom.png");
        std::fs::write(&path, png(256, 256)).unwrap();
        let mut cfg = Config::default();
        // No icon configured -> default.
        assert_eq!(active_png(&cfg), DEFAULT_PNG);
        assert_eq!(active_svg(&cfg), DEFAULT_SVG);
        // Valid custom icon -> bytes and wrapped SVG.
        cfg.icon = Some(path.to_string_lossy().into_owned());
        assert_eq!(validate_png(&active_png(&cfg)).unwrap(), (256, 256));
        assert!(active_svg(&cfg).contains("data:image/png;base64,"));
        // Missing/broken file falls back to the built-in icon.
        cfg.icon = Some(dir.join("missing.png").to_string_lossy().into_owned());
        assert_eq!(active_png(&cfg), DEFAULT_PNG);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
