//! The icons, from arke-ui, plus the colored place icon, which draws a plain folder as the file
//! list does (`explorer::kind_icon`).

use arke_core::filetype::FileKind;
pub(crate) use arke_ui::assets::{Assets, Icon, RING_TRACK, ring_arc};
use gpui::{AnyElement, Hsla, IntoElement, ParentElement, Pixels, Styled, div, svg};

use crate::theme;

/// The padlock File Explorer puts on a BitLocker drive that is locked (#623): a small lock on a
/// rounded patch of the surface colour, over the drive icon's bottom-right corner. `icon` is the
/// size of the drive icon `visual` was drawn at.
pub(crate) fn with_lock_badge(visual: AnyElement, icon: Pixels) -> AnyElement {
    let size = (icon * 0.62).max(theme::scaled_px(9.));
    let layer = |path: Icon, color: gpui::Rgba| {
        svg()
            .absolute()
            .top_0()
            .left_0()
            .size(size)
            .path(path.path())
            .text_color(color)
    };
    div()
        .relative()
        .flex_none()
        .child(visual)
        .child(
            div()
                .absolute()
                .right(gpui::px(-3.))
                .bottom(gpui::px(-3.))
                .size(size)
                .child(layer(Icon::LinkBadgeFill, theme::surface()))
                .child(layer(Icon::Lock, theme::text())),
        )
        .into_any_element()
}

/// [`tinted`] for a drive's icon: with the lock when the drive at `root` is a locked BitLocker
/// drive.
pub(crate) fn drive_icon(
    icon: Icon,
    size: Pixels,
    color: impl Into<Hsla>,
    root: &std::path::Path,
) -> AnyElement {
    let visual = tinted(icon, size, color);
    if crate::locked_drives::is_locked(root) {
        with_lock_badge(visual, size)
    } else {
        visual
    }
}

/// A place icon in its own color, like the known folders in File Explorer and Files: a soft
/// tinted fill under the line, both from [`theme::place_tint`]. A plain folder is the amber
/// folder; any other icon is a plain line in `color`. For the sidebar, Home and Ctrl+T; menus and
/// settings keep one-color line icons.
pub(crate) fn tinted(icon: Icon, size: Pixels, color: impl Into<Hsla>) -> AnyElement {
    if icon.path().starts_with("cypher/") {
        return cypher(icon.path(), size).into_any_element();
    }
    if icon == Icon::Folder {
        return crate::explorer::kind_icon(FileKind::Folder, size);
    }
    let layer = |icon: Icon, color: Hsla| {
        svg()
            .absolute()
            .top_0()
            .left_0()
            .size(size)
            .path(icon.path())
            .text_color(color)
    };
    match (theme::place_tint(icon), icon.tint_layer()) {
        (Some((line, fill)), Some(under)) => div()
            .relative()
            .size(size)
            .flex_none()
            .child(layer(under, fill.into()))
            .child(layer(icon, line.into()))
            .into_any_element(),
        _ => svg()
            .path(icon.path())
            .size(size)
            .flex_none()
            .text_color(color)
            .into_any_element(),
    }
}

/// Render the original Cypher outlines with the desktop accent.
pub(crate) fn cypher(path: &'static str, size: Pixels) -> gpui::Div {
    div()
        .size(size)
        .flex_none()
        .child(svg().path(path).size(size).text_color(theme::signal()))
}

#[derive(Clone, Debug, serde::Deserialize, PartialEq)]
pub(crate) struct Share {
    pub uri: String,
    pub server: String,
    pub path: Option<std::path::PathBuf>,
    pub saved: bool,
    pub auto: bool,
    pub state: String,
    pub space: Option<(u64, u64)>,
}

pub(crate) static SHARE_REVISION: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

pub(crate) fn share_request(action: &str, value: &str) -> std::io::Result<Vec<u8>> {
    use std::io::Write as _;
    use std::process::{Command, Stdio};
    let limit = match action {
        "connect" | "save" | "unmount" => "90s",
        "restore" => "12s",
        _ => "6s",
    };
    let mut child = Command::new("/usr/bin/timeout")
        .args(["--kill-after=2s", limit])
        .arg(std::env::current_exe()?.with_file_name("omarke-shares"))
        .arg(action)
        .arg("--details")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    if let Some(mut input) = child.stdin.take() {
        input.write_all(value.as_bytes())?;
    }
    let output = child.wait_with_output()?;
    if matches!(output.status.code(), Some(124 | 137)) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::TimedOut,
            "The server did not respond in time. Check the connection and try again.",
        ));
    }
    if !output.status.success() {
        return Err(std::io::Error::other(
            String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        ));
    }
    if !matches!(action, "list" | "uri") {
        SHARE_REVISION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    Ok(output.stdout)
}

pub(crate) fn locations(paths: &[std::path::PathBuf], network: bool) -> Result<String, String> {
    #[cfg(target_os = "linux")]
    let mounts = if network {
        arke_platform::linux::mounts::mounts()
    } else {
        vec![]
    };
    let mut lines = Vec::new();
    for path in paths {
        if !network {
            lines.push(path.display().to_string());
            continue;
        }
        #[cfg(target_os = "linux")]
        if let Some(mount) =
            arke_platform::linux::mounts::mount_of(&mounts, path).filter(|m| m.is_network())
        {
            if matches!(
                mount.fs_type.as_str(),
                "fuse.gvfsd-fuse" | "cifs" | "smb3" | "fuse.sshfs" | "nfs" | "nfs4"
            ) {
                let data = share_request("uri", path.to_str().ok_or("Invalid path")?)
                    .map_err(|e| e.to_string())?;
                lines.push(serde_json::from_slice::<String>(&data).map_err(|e| e.to_string())?);
                continue;
            }
            let tail = path.strip_prefix(&mount.point).map_err(|e| e.to_string())?;
            let base = mount.source.trim_end_matches('/');
            lines.push(if tail.as_os_str().is_empty() {
                base.to_string()
            } else {
                format!("{base}/{}", tail.display())
            });
            continue;
        }
        return Err("This location has no mounted network path".into());
    }
    if lines.is_empty() {
        return Err("No path selected".into());
    }
    Ok(lines.join("\n"))
}

pub(crate) fn cycle_folder(path: std::path::PathBuf, cx: &mut gpui::App) {
    crate::settings::SettingsStore::global(cx).update(cx, |store, cx| {
        store.update(
            |s| {
                let next = (s
                    .folder_colors
                    .get(&path)
                    .copied()
                    .unwrap_or(0)
                    .saturating_add(1))
                    % 7;
                if next == 0 {
                    s.folder_colors.remove(&path);
                } else {
                    s.folder_colors.insert(path, next);
                }
            },
            cx,
        )
    });
    theme::touch();
    cx.refresh_windows();
}
pub(crate) fn folder_color(path: &std::path::Path, cx: &gpui::App) -> Option<gpui::Rgba> {
    let store = crate::settings::SettingsStore::try_global(cx)?;
    store
        .read(cx)
        .settings
        .folder_colors
        .get(path)
        .copied()
        .map(theme::folder_override)
}
pub(crate) fn colored_folder(color: gpui::Rgba, size: Pixels) -> AnyElement {
    svg()
        .path(Icon::Folder.path())
        .size(size)
        .flex_none()
        .text_color(color)
        .into_any_element()
}

#[cfg(test)]
mod omarke_tests {
    use super::*;

    #[test]
    fn paths_keep_spaces_without_shell_quoting() {
        let paths = ["/tmp/one two".into(), "/tmp/example".into()];
        assert_eq!(
            locations(&paths, false).unwrap(),
            "/tmp/one two\n/tmp/example"
        );
        assert!(locations(&[], false).is_err());
    }
}
