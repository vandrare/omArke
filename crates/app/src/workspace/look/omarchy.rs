//! Follow Omarchy's generated palette without writing to Arke's preferences.
use std::cell::Cell;
use std::path::PathBuf;
use std::time::Duration;

use super::Workspace;
use crate::settings::{Accent, DesktopOpacity, GlassMode};
use gpui::{Context, Window};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Colors {
    pub dark: bool,
    pub accent: u32,
    pub surfaces: [u32; 4],
    pub details: [u32; 9],
}

thread_local! {
    pub(super) static GLASS: Cell<DesktopOpacity> = const { Cell::new(DesktopOpacity::SOLID) };
    pub(super) static FONT: std::cell::RefCell<Option<(String,u32)>> = const { std::cell::RefCell::new(None) };
    static CURRENT: Cell<Option<Colors>> = const { Cell::new(None) };
}

pub(super) fn current() -> Option<Colors> {
    CURRENT.get()
}

fn parse(source: &str) -> Option<Colors> {
    let table = source.parse::<toml::Table>().ok()?;
    let color = |key: &str| Accent::parse_hex(table.get(key)?.as_str()?);
    let bg = color("background")?;
    let fg = color("foreground")?;
    let brightness = |rgb: u32| 299 * (rgb >> 16) + 587 * ((rgb >> 8) & 255) + 114 * (rgb & 255);
    let dark = match table.get("mode").and_then(toml::Value::as_str) {
        Some("light") => false,
        Some("dark") => true,
        _ => brightness(bg) < brightness(fg),
    };
    let ground = color("dark_background").unwrap_or(bg);
    let overlay = color("lighter_background").unwrap_or(bg);
    Some(Colors {
        dark,
        accent: color("accent")?,
        surfaces: [ground, bg, overlay, fg],
        details: [
            "selection",
            "muted",
            "red",
            "green",
            "yellow",
            "blue",
            "magenta",
            "cyan",
            "orange",
        ]
        .map(|key| color(key).unwrap_or(u32::MAX)),
    })
}

fn refresh_rounding() -> bool {
    use std::sync::Mutex;
    use std::time::Instant;
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let Ok(mut last) = LAST.try_lock() else {
        return false;
    };
    if last.is_some_and(|t| t.elapsed().as_secs() < 12) {
        return false;
    }
    *last = Some(Instant::now());
    drop(last);
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_none() {
        return false;
    }
    let Some(radius) = std::process::Command::new("hyprctl")
        .args(["-j", "getoption", "decoration:rounding"])
        .output()
        .ok()
        .and_then(|o| serde_json::from_slice::<serde_json::Value>(&o.stdout).ok())
        .and_then(|v| v["int"].as_u64())
    else {
        return false;
    };
    crate::theme::set_rounding(radius.min(32) as u32)
}

fn read(path: &std::path::Path) -> Option<Colors> {
    parse(&std::fs::read_to_string(path).ok()?)
}

fn shell_font(source: &str) -> Option<(String, u32)> {
    let table = source.parse::<toml::Table>().ok()?;
    let font = table.get("font")?;
    let family = font
        .get("family")
        .and_then(toml::Value::as_str)
        .unwrap_or("")
        .trim()
        .to_owned();
    let size = font
        .get("base-size")
        .and_then(toml::Value::as_integer)
        .unwrap_or(12)
        .clamp(9, 20);
    Some((family, size as u32))
}

fn read_font(prefs: &std::path::Path) -> Option<(String, u32)> {
    shell_font(&std::fs::read_to_string(prefs.with_file_name("shell.toml")).ok()?)
}

pub(in crate::workspace) fn follow(window: &mut Window, cx: &mut Context<Workspace>) {
    if std::env::var_os("ARKE_NO_OMARCHY").is_some() {
        return;
    }
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return;
    };
    let state = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".local/state"));
    let path = state.join("omarchy/current/theme/colors.toml");

    let toggles = state.join("omarchy/toggles/hypr");
    let settings = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".config"))
        .join("omarchy/omasettings.json");
    let mut font = read_font(&settings);
    FONT.replace(font.clone());
    let mut glass = read_opacity(&toggles, &settings);
    GLASS.set(glass);
    let mut modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
    let mut previous = read(&path);
    cx.spawn_in(window, async move |this, cx| {
        cx.background_executor()
            .timer(Duration::from_millis(400))
            .await;
        if this.upgrade().is_some() {
            cx.background_executor()
                .spawn(async {
                    sync_surfaces();
                })
                .await;
        }
    })
    .detach();
    refresh_rounding();
    CURRENT.set(previous);
    cx.spawn_in(window, async move |this, cx| {
        loop {
            cx.background_executor().timer(Duration::from_secs(2)).await;
            if this.upgrade().is_none() {
                break;
            }
            let file = path.clone();
            let toggle = toggles.clone();
            let prefs = settings.clone();
            let (stamp, next, rounded, next_glass, next_font) = cx
                .background_executor()
                .spawn(async move {
                    let stamp = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
                    let next = if stamp.is_some() && stamp == modified {
                        None
                    } else {
                        read(&file)
                    };
                    (
                        stamp,
                        next,
                        refresh_rounding(),
                        read_opacity(&toggle, &prefs),
                        read_font(&prefs),
                    )
                })
                .await;
            if next.is_some() {
                modified = stamp;
            }
            if font == next_font
                && glass == next_glass
                && !rounded
                && (previous == next || next.is_none())
            {
                continue;
            }
            // Hyprland can clear per-window properties when its configuration reloads.
            if glass != next_glass && BLUR.load(std::sync::atomic::Ordering::Relaxed) != 0 {
                crate::explorer::spawn_thread("omarke-resync", sync_surfaces);
            }
            font = next_font;
            FONT.replace(font.clone());
            glass = next_glass;
            GLASS.set(glass);
            previous = next.or(previous);
            CURRENT.set(previous);
            if this
                .update_in(cx, |workspace, window, cx| {
                    workspace.sync_look(window, cx);
                    window.refresh();
                })
                .is_err()
            {
                break;
            }
        }
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typography_reads_shell_and_bounds_sizes() {
        assert_eq!(
            shell_font("[font]\nfamily='JetBrainsMono Nerd Font'\nbase-size=18"),
            Some(("JetBrainsMono Nerd Font".into(), 18))
        );
        assert_eq!(
            shell_font("[font]\nbase-size=99"),
            Some((String::new(), 20))
        );
        assert_eq!(shell_font("broken"), None);
    }

    #[test]
    fn omarchy_colors() {
        let input = "mode='light'\nbackground='#fff'\nforeground='#222'\naccent='#abcdef' # blue";
        let colors = parse(input).unwrap();
        assert!(!colors.dark);
        let palette = parse(&format!(
            "{input}\nred='#e5545a'\nselection='#202329'\ngreen='#0fc'"
        ))
        .unwrap();
        assert_eq!(palette.details[0], 0x202329);
        assert_eq!(palette.details[2], 0xe5545a);
        assert_eq!(palette.details[3], 0x00ffcc);
        assert_eq!(colors.accent, 0xabcdef);
        assert_eq!(colors.surfaces, [0xffffff, 0xffffff, 0xffffff, 0x222222]);
        assert!(parse(&input.replace("#abcdef", "invalid")).is_none());
        assert!(parse("background = ").is_none());
        let dark = parse("background='#151617'\nforeground='#fff'\naccent='#abc'\ndark_background='#000'\nlighter_background='#333'").unwrap();
        assert!(dark.dark);
        assert_eq!(dark.surfaces, [0, 0x151617, 0x333333, 0xffffff]);
    }
}

fn read_opacity(toggles: &std::path::Path, prefs: &std::path::Path) -> DesktopOpacity {
    if toggles.join("window-opaque.lua").exists()
        || (!toggles.exists() && current_theme_missing(toggles))
    {
        return DesktopOpacity::SOLID;
    }
    let glass = toggles.join("window-glassy.lua").exists();
    let data = std::fs::read(prefs)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .unwrap_or_default();
    let profile = &data["transparency"][if glass { "glassy" } else { "transparent" }];
    let pct =
        |key: &str, default: f64| profile[key].as_f64().unwrap_or(default).clamp(10., 100.) as f32;
    DesktopOpacity {
        mode: if glass {
            GlassMode::Glassy
        } else {
            GlassMode::Transparent
        },
        active: pct("active", if glass { 75. } else { 98.5 }),
        inactive: pct("inactive", if glass { 75. } else { 96. }),
        blur: glass
            && !toggles.join("no-animations.lua").exists()
            && profile["strength"].as_u64() != Some(0),
    }
}

fn current_theme_missing(toggles: &std::path::Path) -> bool {
    !toggles
        .parent()
        .and_then(|p| p.parent())
        .is_some_and(|p| p.join("current/theme/colors.toml").exists())
}

// Per-window overrides disappear with the window. Never change Hyprland's
// global settings or another process's windows.
static BLUR: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
pub(super) fn request_surface(blur: bool) {
    use std::sync::atomic::Ordering;
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_none()
        || std::env::var_os("ARKE_NO_OMARCHY").is_some()
    {
        return;
    }
    let wanted = if blur { 2 } else { 1 };
    if BLUR.swap(wanted, Ordering::Relaxed) != wanted {
        crate::explorer::spawn_thread("omarke-surface", sync_surfaces);
    }
}
fn sync_surfaces() {
    use std::process::Command;
    use std::sync::atomic::Ordering;
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let Ok(_guard) = LOCK.lock() else { return };
    let wanted = BLUR.load(Ordering::Relaxed);
    if wanted == 0 {
        return;
    }
    // The only interpolated values are our numeric PID and a boolean.
    // Resolve each window at dispatch time so a stale address cannot target another app.
    let script = format!(
        r#"
        for _,w in ipairs(hl.get_windows()) do
            if w.pid=={} and w.class=="omarke" and w.mapped then
                for k,v in pairs({{opacity="1",opacity_inactive="1",no_blur="{}"}}) do
                    hl.dispatch(hl.dsp.window.set_prop({{window=w,prop=k,value=v}}))
                end
            end
        end"#,
        std::process::id(),
        wanted != 2
    );
    match Command::new("hyprctl").args(["eval", &script]).output() {
        Ok(out) if out.status.success() && out.stdout.starts_with(b"ok") => (),
        Ok(out) => log::warn!(
            "Hyprland surface settings: {}",
            String::from_utf8_lossy(&out.stdout)
        ),
        Err(err) => log::warn!("Hyprland surface settings: {err}"),
    }
}
#[cfg(test)]
mod profile_tests {
    use super::*;
    #[test]
    fn omarchy_saved_levels() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path();
        let conf = path.join("prefs.json");
        assert_eq!(read_opacity(path, &conf).active, 98.5);
        std::fs::write(&conf,r#"{"transparency":{"transparent":{"inactive":50.5},"glassy":{"active":90,"inactive":70}}}"#).unwrap();
        assert_eq!(read_opacity(path, &conf).inactive, 50.5);
        std::fs::write(path.join("window-glassy.lua"), "").unwrap();
        let p = read_opacity(path, &conf);
        assert_eq!((p.active, p.inactive, p.blur), (90., 70., true));
        std::fs::write(path.join("window-opaque.lua"), "").unwrap();
        assert_eq!(read_opacity(path, &conf), DesktopOpacity::SOLID);
    }
}
