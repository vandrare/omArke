//! The window's look: light or dark, accent, tint, material and the other appearance settings,
//! applied from settings and the system.

#[cfg(target_os = "linux")]
pub(super) mod omarchy;

use gpui::{App, Context, Window, WindowAppearance};

use super::Workspace;
use crate::explorer::Explorer;
use crate::settings::SettingsStore;
use crate::theme;

pub(super) fn omarchy_accent() -> Option<u32> {
    #[cfg(target_os = "linux")]
    if let Some(c) = omarchy::current() {
        return Some(c.accent);
    }
    None
}

/// Actual accent color for the setting; `None` is the default Arke orange.
pub(crate) fn chosen_accent(accent: crate::settings::Accent) -> Option<u32> {
    match accent {
        crate::settings::Accent::Arke => None,
        // Fall back to the default if the system color cannot be read.
        crate::settings::Accent::Windows => {
            omarchy_accent().or_else(crate::platform::sys::system_accent)
        }
        crate::settings::Accent::Color(color) => Some(color),
    }
}

/// Applies light/dark mode and accent. Mode priority: ARKE_THEME, then settings, then system.
/// With Mica the window frame follows too, so Mica picks up the same color.
pub(crate) fn apply_theme(window: &mut Window, cx: &mut App) {
    let forced = std::env::var("ARKE_THEME")
        .ok()
        .and_then(|v| match v.as_str() {
            "light" => Some(false),
            "dark" => Some(true),
            _ => None,
        });
    let look = SettingsStore::global(cx).read(cx).settings.clone();
    #[cfg(target_os = "linux")]
    let desktop = omarchy::current()
        .filter(|_| forced.is_none() && look.theme == crate::settings::ThemeMode::System);
    #[cfg(target_os = "linux")]
    theme::set_desktop_colors(desktop.map(|c| (c.surfaces, c.details)));
    let accent = chosen_accent(look.accent);

    #[cfg(target_os = "linux")]
    let forced = forced.or_else(|| desktop.map(|c| c.dark));
    // Before the accent and tint: they are worked out against the dark palette.
    theme::set_dark_gray(look.dark_shade == crate::settings::DarkShade::Gray);
    theme::set_sidebar_collapsed(look.sidebar_collapsed);
    theme::set_accent(accent);
    theme::set_tint(match look.tint {
        crate::settings::Tint::None
        | crate::settings::Tint::Paper
        | crate::settings::Tint::White => None,
        crate::settings::Tint::Accent => Some(accent.unwrap_or(theme::ARKE_ACCENT)),
        crate::settings::Tint::Color(color) => Some(color),
    });
    // The sidebar and top bar in the file list's color (#576).
    theme::set_frame_paper(look.tint == crate::settings::Tint::Paper);
    // The file list in pure white in the light theme.
    theme::set_white_paper(look.tint == crate::settings::Tint::White);
    crate::prefs::apply(&look, cx);
    theme::set_omarchy(
        look.follow_rounding,
        look.semantic_icons,
        look.toolbar_pct,
        look.preview_pct,
    );
    #[cfg(target_os = "linux")]
    arke_platform::linux::terminal::set_preference(look.terminal_app);
    #[cfg(target_os = "linux")]
    let shell = look
        .follow_shell_font
        .then(|| omarchy::FONT.with_borrow(Clone::clone))
        .flatten();
    #[cfg(not(target_os = "linux"))]
    let shell: Option<(String, u32)> = None;
    let (family, base) = shell.as_ref().map_or(
        (look.font.as_str(), look.global_size.clamp(12, 18)),
        |(family, size)| (family.as_str(), *size),
    );
    theme::set_font(family);
    theme::set_typography(
        base,
        look.header_size,
        look.sidebar_size,
        look.filename_size,
        look.footer_size,
    );
    theme::set_scale(look.ui_scale);
    theme::set_sidebar_base(look.sidebar_width);
    theme::set_density(look.density);
    theme::set_backdrop(
        look.background_image
            .clone()
            .map(|path| (path, f32::from(look.background_opacity.min(100)) / 100.)),
    );
    // Material follows the setting; machines without Mica always get solid (Acrylic included).
    theme::set_mica(look.material != crate::settings::Material::Solid);
    theme::set_acrylic(look.material == crate::settings::Material::Acrylic);
    let profile = look.transparency.resolve(desktop_opacity());
    #[cfg(target_os = "linux")]
    omarchy::request_surface(profile.blur);
    window.set_background_appearance(
        if cfg!(target_os = "linux") && (profile.active < 100. || profile.inactive < 100.) {
            if profile.blur {
                gpui::WindowBackgroundAppearance::Blurred
            } else {
                gpui::WindowBackgroundAppearance::Transparent
            }
        } else if theme::mica() {
            match look.material {
                crate::settings::Material::MicaAlt => {
                    gpui::WindowBackgroundAppearance::MicaAltBackdrop
                }
                crate::settings::Material::Acrylic => {
                    gpui::WindowBackgroundAppearance::AcrylicBackdrop
                }
                crate::settings::Material::Mica | crate::settings::Material::Solid => {
                    gpui::WindowBackgroundAppearance::MicaBackdrop
                }
            }
        } else {
            gpui::WindowBackgroundAppearance::Opaque
        },
    );
    let chosen = match SettingsStore::global(cx).read(cx).settings.theme {
        crate::settings::ThemeMode::Light => Some(false),
        crate::settings::ThemeMode::Dark => Some(true),
        crate::settings::ThemeMode::System => None,
    };
    // Run as another account than the desktop's, "System" is the desktop's (#1118).
    let dark = forced
        .or(chosen)
        .or_else(|| crate::platform::sys::desktop_user_light_theme().map(|light| !light))
        .unwrap_or_else(|| is_dark(window.appearance()));
    if dark != theme::is_dark() {
        theme::set_dark(dark);
        window.refresh();
    }
    if theme::mica()
        && let Some(hwnd) = Explorer::owner_from(window)
    {
        crate::platform::sys::set_dark_frame(hwnd, dark);
    }
}

const fn is_dark(appearance: WindowAppearance) -> bool {
    matches!(
        appearance,
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}

impl Workspace {
    /// Applies the configured mode and accent, and repaints everything if it differs from what this
    /// window last drew. The look is app-wide, so another window may have applied it first.
    pub(super) fn sync_look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        apply_theme(window, cx);
        let look = theme::look();
        if look != self.look_seen {
            self.look_seen = look;
            window.refresh();
        }
    }
}

pub(super) fn desktop_opacity() -> crate::settings::DesktopOpacity {
    #[cfg(target_os = "linux")]
    return omarchy::GLASS.get();
    #[cfg(not(target_os = "linux"))]
    crate::settings::DesktopOpacity::SOLID
}
fn sections(cx: &App) -> crate::settings::DesktopOpacity {
    if cfg!(target_os = "linux")
        && let Some(store) = SettingsStore::try_global(cx)
    {
        return store
            .read(cx)
            .settings
            .transparency
            .resolve(desktop_opacity());
    }
    crate::settings::DesktopOpacity::SOLID
}

// The three rectangles are adjacent. Painting a full-window translucent
// background under the pane would combine the two opacity settings.
pub(super) fn backgrounds(rows: gpui::Pixels, cx: &App) -> impl gpui::IntoElement {
    use gpui::{div, prelude::*};
    let profile = sections(cx);
    let mut chrome = theme::frame();
    chrome.a *= profile.inactive / 100.;
    let mut main = theme::frame();
    main.a *= profile.active / 100.;
    div()
        .absolute()
        .inset_0()
        .flex()
        .flex_col()
        .child(div().flex_none().w_full().h(rows).bg(chrome))
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .child(
                    div()
                        .flex_none()
                        .w(theme::sidebar_width())
                        .h_full()
                        .bg(chrome),
                )
                .child(div().flex_1().h_full().bg(main)),
        )
}

pub(crate) fn solid_sheet(_window: &Window, cx: &App) -> bool {
    sections(cx).active >= 100.
}
