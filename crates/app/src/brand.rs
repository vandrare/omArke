//! The Cypher folder and Omarchy mark share the desktop accent.
use crate::theme;
use gpui::{AnyElement, FontWeight, div, prelude::*, svg};
pub(crate) fn sidebar_mark(show_name: bool) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .flex_none()
        .gap(theme::s_8())
        .mr(theme::s_8())
        .child(
            svg()
                .path("cypher/omarke.svg")
                .size(theme::scaled_px(26.))
                .text_color(theme::signal()),
        )
        .when(show_name, |d| {
            d.child(
                div()
                    .text_size(theme::header_font())
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme::text())
                    .child("Omarke"),
            )
        })
}

pub(crate) fn footer() -> impl IntoElement {
    div()
        .debug_selector(|| "workspace-footer".to_owned())
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .h(theme::scaled_px(32.))
        .px(theme::s_12())
        .border_t_1()
        .border_color(theme::line())
        .text_color(theme::text_muted())
        .text_size(theme::footer_font())
        .child("© Scott Fors 2026")
        .child(format!("ver. {}", crate::build_info::DISPLAY_VERSION))
}
pub(crate) fn about_mark() -> AnyElement {
    svg()
        .path("cypher/omarke.svg")
        .size(theme::scaled_px(64.))
        .flex_none()
        .text_color(theme::signal())
        .into_any_element()
}
