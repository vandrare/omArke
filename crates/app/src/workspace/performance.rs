//! Live, read-only inspection of the current pane and application picture workers.
use super::Workspace;
use crate::{
    components::{Button, Dialog, DialogButtons, DialogWidth},
    explorer::Explorer,
    media::performance,
    theme,
};
use gpui::{
    AnyElement, App, ClickEvent, Context, Entity, FocusHandle, Focusable, KeyBinding, Window,
    actions, div, prelude::*,
};
use std::time::Duration;

actions!(workspace, [ClosePerformance]);
const CONTEXT: &str = "PerformancePanel";
pub(super) fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", ClosePerformance, Some(CONTEXT))]);
}
pub(super) struct Panel {
    pub(super) focus: FocusHandle,
    restore: FocusHandle,
    source: Entity<Explorer>,
    _listing: gpui::Subscription,
    _pictures: Option<gpui::Subscription>,
}
fn ms(d: Duration) -> String {
    format!("{:.1} ms", d.as_secs_f64() * 1000.)
}
fn tip(t: arke_core::ListTiming) -> &'static str {
    let rest = t.total.saturating_sub(t.enumerate + t.sort + t.previews);
    if t.total < arke_core::service::SNAPSHOT_INTERVAL {
        "The listing finished within one preview interval."
    } else if rest > t.enumerate.max(t.sort).max(t.previews) {
        "Most time elapsed outside reading and sorting, including queue and connection checks."
    } else if t.previews > t.enumerate.max(t.sort) {
        "Preparing intermediate listings took the most time."
    } else if t.sort > t.enumerate {
        "Sorting took the most time. Try a simpler sort or turn off grouping."
    } else if t.opening > t.enumerate.saturating_sub(t.opening) {
        "Opening the folder took longer than reading its entries."
    } else {
        "Reading entries and metadata took the most time."
    }
}
impl Workspace {
    pub(super) fn open_performance(
        &mut self,
        source: Entity<Explorer>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let restore = window.focused(cx).unwrap_or_else(|| self.focus_handle(cx));
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        // Observe only while visible. An idle diagnostics panel needs no timer.
        let listing = cx.observe(&source, |_, _, cx| cx.notify());
        let pictures =
            crate::media::MediaStore::existing(cx).map(|m| cx.observe(&m, |_, _, cx| cx.notify()));
        self.performance = Some(Panel {
            focus,
            restore,
            source,
            _listing: listing,
            _pictures: pictures,
        });
        cx.notify();
    }
    fn close_performance(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(p) = self.performance.take() {
            w.focus(&p.restore, cx);
            cx.notify();
        }
    }
    pub(super) fn render_performance(
        &self,
        w: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let p = self.performance.as_ref()?;
        let source = &p.source;
        let location = source.update(cx, |v, cx| v.performance_location(cx));
        let view = source.read(cx);
        let path = view
            .display_path()
            .map_or_else(|| "Folder unavailable".into(), |p| p.display().to_string());
        let listing = view.performance_listing();
        let failed = view.listing_failed();
        let muted = |s: String| {
            div()
                .text_size(theme::fs_12())
                .text_color(theme::text_muted())
                .child(s)
        };
        let row = |label: &'static str, value: String| {
            div()
                .flex()
                .justify_between()
                .gap(theme::s_8())
                .child(label)
                .child(value)
        };
        let mut body = div()
            .id("performance-details")
            .max_h(w.viewport_size().height * 0.65)
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(theme::s_8())
            .child(muted(path))
            .child(div().text_color(theme::signal()).child(location));
        if let Some((entries, t, first, cached)) = listing {
            body = body
                .child(row(
                    "Complete listing",
                    format!("{} entries · {}", entries, ms(t.total)),
                ))
                .child(row(
                    if cached {
                        "First result (cached)"
                    } else {
                        "First result"
                    },
                    ms(first),
                ))
                .child(row("Open folder", ms(t.opening)))
                .child(row(
                    "Read entries and metadata",
                    ms(t.enumerate.saturating_sub(t.opening)),
                ))
                .child(row(
                    "Intermediate listings",
                    format!("{} · {}", t.preview_count, ms(t.previews)),
                ))
                .child(row("Final sort", ms(t.sort)))
                .child(row(
                    "Other time",
                    ms(t.total.saturating_sub(t.enumerate + t.previews + t.sort)),
                ))
                .child(muted(tip(t).to_owned()));
        } else {
            body = body.child(if failed {
                "Listing failed. Close to see the folder error or try refreshing."
            } else {
                "Waiting for the listing to finish…"
            });
        }
        let stats = performance::summary();
        body = body.child(
            div()
                .mt(theme::s_8())
                .text_color(theme::signal())
                .child("Picture thumbnails · all windows"),
        );
        if stats.count == 0 {
            body = body.child(muted(
                "Browse pictures in icon view to collect background load times.".into(),
            ));
        } else {
            let hits = format!("{} of {}", stats.cached, stats.count);
            let latency = format!("{} / {}", ms(stats.mean), ms(stats.p95));
            body = body
                .child(row("Recent background loads", stats.count.to_string()))
                .child(row("Cache hits", hits))
                .child(row("No thumbnail returned", stats.failed.to_string()))
                .child(row("Average / 95th percentile", latency))
                .child(muted(
                    "Up to 128 picture loads, including cache reads and decoding.".into(),
                ));
        }
        let dialog = Dialog::new("folder-performance", "Performance diagnostics")
            .width(DialogWidth::Form)
            .focus_scope(&p.focus)
            .key_context(CONTEXT)
            .on_action(cx.listener(|s, _: &ClosePerformance, w, cx| s.close_performance(w, cx)))
            .on_dismiss(
                cx.listener(|s, _: &gpui::MouseDownEvent, w, cx| s.close_performance(w, cx)),
            )
            .child(body)
            .buttons(DialogButtons::new(
                Button::new("performance-refresh", "Refresh folder")
                    .disabled(listing.is_none() && !failed)
                    .on_click(cx.listener(|s, _: &ClickEvent, _, cx| {
                        if let Some(p) = &s.performance {
                            p.source.update(cx, |v, cx| v.measure_again(cx));
                            cx.notify();
                        }
                    })),
                Button::new("performance-close", "Close")
                    .on_click(cx.listener(|s, _: &ClickEvent, w, cx| s.close_performance(w, cx))),
            ));
        Some(dialog.into_any_element())
    }
}
