//! The Cypher folder and Omarchy mark share the desktop accent.
use crate::theme;
use gpui::{AnyElement, IntoElement, ParentElement, Styled, div, svg};
pub(crate) fn sidebar_mark() -> impl IntoElement {
    div().flex_none().ml(theme::s_4()).mr(theme::s_8()).child(
        svg()
            .path("cypher/omarke.svg")
            .size(theme::icon_lg())
            .text_color(theme::signal()),
    )
}
pub(crate) fn about_mark() -> AnyElement {
    svg()
        .path("cypher/omarke.svg")
        .size(theme::scaled_px(64.))
        .flex_none()
        .text_color(theme::signal())
        .into_any_element()
}
