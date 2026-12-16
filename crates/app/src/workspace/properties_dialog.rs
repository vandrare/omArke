//! Properties hosted by the workspace that owns the requesting pane.
use super::Workspace;
use crate::{
    explorer::Explorer,
    properties::{DismissProperties, Properties},
    theme,
};
use gpui::{
    AnyElement, App, Context, Entity, FocusHandle, Focusable, MouseButton, MouseDownEvent,
    Subscription, Window, WindowHandle, div, prelude::*,
};
use std::path::PathBuf;

pub(super) struct PropertiesDialog {
    pub(super) view: Entity<Properties>,
    restore: FocusHandle,
    _dismiss: Subscription,
}

impl Workspace {
    #[cfg(test)]
    pub(crate) fn properties_for_test(&self) -> Option<Entity<Properties>> {
        self.properties_dialog.as_ref().map(|d| d.view.clone())
    }

    pub(crate) fn properties_owner(
        pane: &Entity<Explorer>,
        cx: &App,
    ) -> Option<WindowHandle<Self>> {
        cx.windows()
            .into_iter()
            .filter_map(|w| w.downcast::<Self>())
            .find(|w| w.read(cx).is_ok_and(|ws| ws.locate(pane).is_some()))
    }

    pub(crate) fn show_properties(
        &mut self,
        targets: Vec<(PathBuf, bool)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.properties_dialog.is_some() {
            return;
        }
        let restore = window.focused(cx).unwrap_or_else(|| self.focus_handle(cx));
        let view = cx.new(|cx| Properties::build(self.services.clone(), targets, true, window, cx));
        let dismiss = cx.subscribe_in(
            &view,
            window,
            |this, _, _: &DismissProperties, window, cx| this.dismiss_properties(window, cx),
        );
        self.properties_dialog = Some(PropertiesDialog {
            view,
            restore,
            _dismiss: dismiss,
        });
        cx.notify();
    }

    fn dismiss_properties(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(dialog) = self.properties_dialog.take() {
            window.focus(&dialog.restore, cx);
            cx.notify();
        }
    }

    pub(super) fn render_properties(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let dialog = self.properties_dialog.as_ref()?;
        let size = Properties::panel_size(window);
        let panel = div()
            .id("properties-panel")
            .debug_selector(|| "properties-panel".into())
            .w(size.width)
            .h(size.height)
            .flex_none()
            .rounded(theme::r_12())
            .shadow(theme::elev_3())
            .overflow_hidden()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(dialog.view.clone());
        let veil = div()
            .id("properties-veil")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme::veil())
            .occlude()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.dismiss_properties(window, cx);
                }),
            )
            .child(crate::motion::appear(
                panel,
                "properties-enter",
                0.,
                crate::motion::SLIDE,
            ));
        Some(veil.into_any_element())
    }
}
