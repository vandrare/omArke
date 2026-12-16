//! Desktop integration controls, sharing the existing settings store.
use super::{
    Page, SettingsPanel,
    rows::{card, choice, switch},
};
use crate::{
    assets::Icon,
    settings::{Accent, StartLocation, ThemeMode},
    theme,
};
use gpui::{AnyElement, Context};
pub(super) fn palette(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    let s = p.s;
    card(
        Icon::Theme,
        "Follow system theme",
        None,
        switch("om-palette", s.theme == ThemeMode::System, |s| {
            s.theme = if s.theme == ThemeMode::System {
                if theme::is_dark() {
                    ThemeMode::Dark
                } else {
                    ThemeMode::Light
                }
            } else {
                ThemeMode::System
            };
        }),
    )
}
pub(super) fn accent(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    let s = p.s;
    card(
        Icon::Accent,
        "Follow Omarchy accent",
        None,
        switch("om-accent", s.accent == Accent::Windows, |s| {
            s.accent = if s.accent == Accent::Windows {
                Accent::Arke
            } else {
                Accent::Windows
            };
        }),
    )
}
pub(super) fn font(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    let s = p.s;
    card(
        Icon::Font,
        "Follow desktop font",
        Some("Turn off to keep the current font or choose another under Appearance.".into()),
        switch("om-font", s.font.is_empty(), |s| {
            s.font = if s.font.is_empty() {
                theme::default_ui_font().to_string()
            } else {
                String::new()
            };
        }),
    )
}
pub(super) fn follow_rounding(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    let s = p.s;
    card(
        Icon::WindowStart,
        "Follow Hyprland rounding",
        None,
        switch("om-follow_rounding", s.follow_rounding, |s| {
            s.follow_rounding = !s.follow_rounding;
        }),
    )
}
pub(super) fn semantic_icons(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    let s = p.s;
    card(
        Icon::Folder,
        "Icon style",
        Some("Use the accent for all icons or theme colors for file types and commands.".into()),
        choice(
            "om-semantic_icons",
            &[(false, "Accent".into()), (true, "Semantic".into())],
            s.semantic_icons,
            |s, v| s.semantic_icons = v,
            p.ui,
        ),
    )
}
pub(super) fn toolbar_pct(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    let s = p.s;
    card(
        Icon::ViewGrid,
        "Toolbar icon size",
        None,
        choice(
            "om-toolbar_pct",
            &[
                (80, "80%".into()),
                (90, "90%".into()),
                (100, "100%".into()),
                (110, "110%".into()),
                (125, "125%".into()),
            ],
            s.toolbar_pct,
            |s, v| s.toolbar_pct = v,
            p.ui,
        ),
    )
}
pub(super) fn preview_pct(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    let s = p.s;
    card(
        Icon::KfPictures,
        "Folder preview size",
        None,
        choice(
            "om-preview_pct",
            &[
                (60, "60%".into()),
                (75, "75%".into()),
                (90, "90%".into()),
                (100, "100%".into()),
            ],
            s.preview_pct,
            |s, v| s.preview_pct = v,
            p.ui,
        ),
    )
}
pub(super) fn spacing(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::Density,
        "Layout spacing",
        Some("Adjust file rows, sidebar items and the space between controls.".into()),
        choice(
            "om-spacing",
            &super::appearance::density_options(),
            p.s.density,
            |s, value| s.density = value,
            p.ui,
        ),
    )
}
pub(super) fn terminal_app(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    let s = p.s;
    card(Icon::Terminal,"External terminal",Some("F4 toggles the embedded terminal. Missing external apps fall back to the system terminal.".into()),choice("om-terminal_app",&[(0,"System default".into()),(1,"Kitty".into()),(2,"Alacritty".into()),(3,"Ghostty".into())],s.terminal_app,|s,v|s.terminal_app=v,p.ui))
}
pub(super) fn codex_menu(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    let s = p.s;
    card(
        Icon::Terminal,
        "Show Open in Codex",
        None,
        switch("om-codex_menu", s.codex_menu, |s| {
            s.codex_menu = !s.codex_menu;
        }),
    )
}
pub(super) fn session(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    let s = p.s;
    card(
        Icon::Restore,
        "Restore tabs, splits and scroll positions",
        Some("Reopen your workspace when starting omArke.".into()),
        switch(
            "om-session",
            s.start_location == StartLocation::LastSession,
            |s| {
                s.start_location = if s.start_location == StartLocation::LastSession {
                    StartLocation::Home
                } else {
                    StartLocation::LastSession
                };
            },
        ),
    )
}
pub(super) fn default_app(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    let s = p.s;
    card(
        Icon::Folder,
        "Use omArke as default file manager",
        None,
        switch("om-default_app", s.open_folders_in_arke, |s| {
            s.open_folders_in_arke = !s.open_folders_in_arke;
            if s.open_folders_in_arke {
                s.keep_running = true;
            };
        }),
    )
}

pub(super) fn shares(_: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let panel = cx.entity().downgrade();
    card(
        Icon::NetDrive,
        "Network shares",
        Some("View mounted shares or reconnect a saved location.".into()),
        super::rows::text_button("manage-shares", "Manage…", move |_, _, cx| {
            let _ = panel.update(cx, |_, cx| cx.emit(super::SettingsEvent::Shares));
        }),
    )
}
