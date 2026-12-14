//! Follow Omarchy's generated palette without writing to Arke's preferences.
use std::cell::Cell;
use std::path::PathBuf;
use std::time::Duration;

use super::Workspace;
use crate::settings::Accent;
use gpui::{Context, Window};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Colors {
    pub dark: bool,
    pub accent: u32,
    pub surfaces: [u32; 4],
    pub details: [u32; 9],
}

thread_local! {
    pub(super) static GLASS: Cell<bool> = const { Cell::new(false) };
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
    if !path.exists() {
        return;
    }
    let opaque = state.join("omarchy/toggles/hypr/window-opaque.lua");
    let mut glass = !opaque.exists();
    GLASS.set(glass);
    let mut modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
    let mut previous = read(&path);
    refresh_rounding();
    CURRENT.set(previous);
    cx.spawn_in(window, async move |this, cx| {
        loop {
            cx.background_executor().timer(Duration::from_secs(2)).await;
            if this.upgrade().is_none() {
                break;
            }
            let file = path.clone();
            let toggle = opaque.clone();
            let (stamp, next, rounded, next_glass) = cx
                .background_executor()
                .spawn(async move {
                    let stamp = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
                    let next = if stamp.is_some() && stamp == modified {
                        None
                    } else {
                        read(&file)
                    };
                    (stamp, next, refresh_rounding(), !toggle.exists())
                })
                .await;
            if next.is_some() {
                modified = stamp;
            }
            if glass == next_glass && !rounded && (previous == next || next.is_none()) {
                continue;
            }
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
