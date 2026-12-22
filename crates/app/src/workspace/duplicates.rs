//! Content-based duplicate review, hosted in the window that requested it.
mod scan;
use super::Workspace;
use crate::{
    components::{Button, ButtonVariant, Checkbox, Dialog, DialogButtons, DialogWidth, error_line},
    explorer::Explorer,
    theme,
};
use arke_core::format::format_size;
use gpui::{
    AnyElement, App, ClickEvent, Context, Entity, FocusHandle, Focusable, KeyBinding, Window,
    actions, div, prelude::*,
};
pub(crate) use scan::Cleanup;
use scan::{Progress, Results};
use std::{
    collections::HashSet,
    path::PathBuf,
    sync::{Arc, atomic::Ordering},
    time::Duration,
};

actions!(workspace, [CloseDuplicates]);
const CONTEXT: &str = "DuplicateFinder";
const PAGE: usize = 32;
pub(super) fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", CloseDuplicates, Some(CONTEXT))]);
}

pub(super) struct Finder {
    pub(super) focus: FocusHandle,
    restore: FocusHandle,
    source: Entity<Explorer>,
    roots: Vec<PathBuf>,
    hidden: bool,
    progress: Arc<Progress>,
    results: Option<Results>,
    error: Option<String>,
    chosen: HashSet<(usize, usize)>,
    rows: Vec<(usize, usize)>,
    page: usize,
    confirming: bool,
}
impl Drop for Finder {
    fn drop(&mut self) {
        self.progress.cancel.store(true, Ordering::Relaxed);
    }
}
impl Finder {
    fn toggle(&mut self, g: usize, i: usize, on: bool) {
        if self.confirming {
            return;
        }
        let Some(group) = self.results.as_ref().and_then(|r| r.groups.get(g)) else {
            return;
        };
        if !on {
            self.chosen.remove(&(g, i));
        } else if group.files.get(i).is_some_and(|f| f.trashable)
            && (0..group.files.len()).any(|j| j != i && !self.chosen.contains(&(g, j)))
        {
            self.chosen.insert((g, i));
        }
    }
}

impl Workspace {
    pub(super) fn find_duplicates(
        &mut self,
        source: Entity<Explorer>,
        roots: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if roots.is_empty() || self.duplicates.is_some() {
            return;
        }
        let restore = window.focused(cx).unwrap_or_else(|| self.focus_handle(cx));
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        self.duplicates = Some(Finder {
            focus,
            restore,
            source,
            roots,
            hidden: false,
            progress: Arc::default(),
            results: None,
            error: None,
            chosen: HashSet::new(),
            rows: vec![],
            page: 0,
            confirming: false,
        });
        self.scan_duplicates(cx);
    }
    fn scan_duplicates(&mut self, cx: &mut Context<Self>) {
        let Some(d) = self.duplicates.as_mut() else {
            return;
        };
        d.progress.cancel.store(true, Ordering::Relaxed);
        d.progress = Arc::default();
        d.error = None;
        d.results = None;
        d.chosen.clear();
        d.rows.clear();
        d.page = 0;
        d.confirming = false;
        let roots = d.roots.clone();
        let hidden = d.hidden;
        let state = d.progress.clone();
        let worker = state.clone();
        let work = cx
            .background_executor()
            .spawn(async move { scan::search(&roots, hidden, &worker) });
        let tick = state.clone();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
                if tick.cancel.load(Ordering::Relaxed)
                    || !this
                        .update(cx, |this, cx| {
                            let active = this.duplicates.as_ref().is_some_and(|d| {
                                Arc::ptr_eq(&d.progress, &tick)
                                    && d.results.is_none()
                                    && d.error.is_none()
                            });
                            if active {
                                cx.notify();
                            }
                            active
                        })
                        .unwrap_or(false)
                {
                    break;
                }
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                let Some(d) = this
                    .duplicates
                    .as_mut()
                    .filter(|d| Arc::ptr_eq(&d.progress, &state))
                else {
                    return;
                };
                match result {
                    Ok(results) => {
                        d.rows = results
                            .groups
                            .iter()
                            .enumerate()
                            .flat_map(|(g, group)| (0..group.files.len()).map(move |i| (g, i)))
                            .collect();
                        d.results = Some(results);
                    }
                    Err(err) => d.error = Some(err.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    fn dismiss_duplicates(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(d) = &mut self.duplicates
            && d.confirming
        {
            d.confirming = false;
            d.page = 0;
            cx.notify();
            return;
        }
        if let Some(d) = self.duplicates.take() {
            window.focus(&d.restore, cx);
            cx.notify();
        }
    }
    fn confirm_duplicates(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(d) = self.duplicates.as_mut() else {
            return;
        };
        let Some(plan) = d.results.as_ref().and_then(|r| r.approve(&d.chosen)) else {
            return;
        };
        if !d.confirming {
            d.confirming = true;
            d.page = 0;
            cx.notify();
            return;
        }
        let source = d.source.clone();
        if self.locate(&source).is_none() {
            return;
        }
        let d = self.duplicates.take().unwrap();
        window.focus(&d.restore, cx);
        source.update(cx, |e, cx| e.trash_duplicates(plan, cx));
        cx.notify();
    }
    pub(super) fn render_duplicates(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let d = self.duplicates.as_ref()?;
        let title = if d.confirming {
            "Move selected copies to Trash?"
        } else {
            "Find duplicate files"
        };
        let mut dialog = Dialog::new("duplicates", title)
            .width(DialogWidth::Form)
            .key_context(CONTEXT)
            .focus_scope(&d.focus)
            .on_action(
                cx.listener(|this, _: &CloseDuplicates, w, cx| this.dismiss_duplicates(w, cx)),
            )
            .on_dismiss(
                cx.listener(|this, _: &gpui::MouseDownEvent, w, cx| this.dismiss_duplicates(w, cx)),
            );
        let muted = |s: String| {
            div()
                .text_size(theme::fs_12())
                .text_color(theme::text_muted())
                .child(s)
        };
        if !d.confirming {
            let weak = cx.weak_entity();
            let roots = if d.roots.len() == 1 {
                d.roots[0].display().to_string()
            } else {
                format!("{} selected folders", d.roots.len())
            };
            dialog = dialog.child(muted(roots)).child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        Checkbox::new("dupe-hidden", "Include hidden items", d.hidden)
                            .key_stop()
                            .on_toggle(move |on, _, cx| {
                                let _ = weak.update(cx, |this, cx| {
                                    if let Some(d) = &mut this.duplicates
                                        && !d.confirming
                                    {
                                        d.hidden = on;
                                        this.scan_duplicates(cx);
                                    }
                                });
                            }),
                    )
                    .child(
                        Button::new("rescan", "Rescan")
                            .variant(ButtonVariant::Subtle)
                            .on_click(
                                cx.listener(|this, _: &ClickEvent, _, cx| this.scan_duplicates(cx)),
                            ),
                    ),
            );
        }
        if let Some(err) = &d.error {
            dialog = dialog.child(error_line(err.clone()));
        } else if let Some(result) = &d.results {
            let count = d.chosen.len();
            let bytes = d
                .chosen
                .iter()
                .fold(0u64, |n, (g, _)| n.saturating_add(result.groups[*g].bytes));
            if d.confirming {
                dialog=dialog.child(format!("{} selected · {}",count,format_size(bytes))).child(muted("These files will be checked again. At least one copy of each file will remain. Trash must be available.".into()));
            } else {
                let summary = if result.groups.is_empty() {
                    "No duplicates found".into()
                } else {
                    format!(
                        "{} group{} · {} matching files · {} in extra copies",
                        result.groups.len(),
                        if result.groups.len() == 1 { "" } else { "s" },
                        d.rows.len(),
                        format_size(result.extra)
                    )
                };
                dialog = dialog.child(summary).child(muted(format!(
                    "{} files scanned · {} skipped · {} unreadable or changed",
                    d.progress.files.load(Ordering::Relaxed),
                    result.skipped,
                    result.unreadable
                )));
            }
            if !d.rows.is_empty() {
                let total = if d.confirming { count } else { d.rows.len() };
                let pages = total.div_ceil(PAGE);
                let rows = d
                    .rows
                    .iter()
                    .copied()
                    .filter(|key| !d.confirming || d.chosen.contains(key))
                    .skip(d.page * PAGE)
                    .take(PAGE);
                let mut list = div()
                    .id(("duplicate-files", d.page * 2 + usize::from(d.confirming)))
                    .max_h((window.viewport_size().height * 0.36).min(theme::scaled_px(320.)))
                    .overflow_y_scroll();
                let mut last = None;
                for (offset, (g, i)) in rows.enumerate() {
                    let group = &result.groups[g];
                    let file = &group.files[i];
                    if last != Some(g) {
                        list = list.child(
                            div()
                                .py(theme::s_6())
                                .text_size(theme::fs_12())
                                .text_color(theme::diff_unique())
                                .child(format!(
                                    "Group {} · {} copies · {} each",
                                    g + 1,
                                    group.files.len(),
                                    format_size(group.bytes)
                                )),
                        );
                        last = Some(g);
                    }
                    let checked = d.chosen.contains(&(g, i));
                    let keep = !checked
                        && !(0..group.files.len()).any(|j| j != i && !d.chosen.contains(&(g, j)));
                    let mut line = div().flex().gap(theme::s_8()).py(theme::s_4());
                    if !d.confirming {
                        let weak = cx.weak_entity();
                        let label = if !file.trashable {
                            "No Trash"
                        } else if keep {
                            "Keep"
                        } else {
                            "Trash"
                        };
                        line = line.child(
                            div().flex_none().w(theme::scaled_px(94.)).child(
                                Checkbox::new(
                                    ("dupe-file", d.page * PAGE + offset),
                                    label,
                                    checked,
                                )
                                .key_stop()
                                .disabled(!file.trashable || keep)
                                .on_toggle(move |on, _, cx| {
                                    let _ = weak.update(cx, |this, cx| {
                                        if let Some(d) = &mut this.duplicates {
                                            d.toggle(g, i, on);
                                            cx.notify();
                                        }
                                    });
                                }),
                            ),
                        );
                    }
                    list = list.child(
                        line.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(theme::fs_12())
                                .child(file.path.display().to_string()),
                        ),
                    );
                }
                dialog = dialog.child(list);
                if pages > 1 {
                    let mut nav = div().flex().items_center().justify_between();
                    for (idx, step) in [("Previous", -1isize), ("Next", 1)] {
                        let next = d.page.saturating_add_signed(step).min(pages - 1);
                        nav = nav.child(Button::new(idx, idx).disabled(next == d.page).on_click(
                            cx.listener(move |this, _: &ClickEvent, _, cx| {
                                if let Some(d) = &mut this.duplicates {
                                    d.page = next;
                                    cx.notify();
                                }
                            }),
                        ));
                        if step < 0 {
                            nav = nav.child(format!("{} / {pages}", d.page + 1));
                        }
                    }
                    dialog = dialog.child(nav);
                }
                if !d.confirming {
                    dialog = dialog.child(muted(format!(
                        "{count} selected · {} · Keep at least one per group",
                        format_size(bytes)
                    )));
                }
            }
        } else {
            let total = d.progress.candidates.load(Ordering::Relaxed);
            dialog = dialog.child(if total == 0 {
                format!(
                    "Scanning folders… {} files",
                    d.progress.files.load(Ordering::Relaxed)
                )
            } else {
                format!(
                    "Checking contents… {} of {total}",
                    d.progress.hashed.load(Ordering::Relaxed)
                )
            });
        }
        Some(
            dialog
                .buttons(
                    DialogButtons::new(
                        Button::new(
                            "duplicates-close",
                            if d.confirming { "Back" } else { "Close" },
                        )
                        .on_click(
                            cx.listener(|this, _: &ClickEvent, w, cx| {
                                this.dismiss_duplicates(w, cx)
                            }),
                        ),
                        Button::new(
                            "duplicates-review",
                            if d.confirming {
                                "Move to Trash"
                            } else {
                                "Review selected"
                            },
                        )
                        .disabled(d.chosen.is_empty())
                        .on_click(
                            cx.listener(|this, _: &ClickEvent, w, cx| {
                                this.confirm_duplicates(w, cx)
                            }),
                        ),
                    )
                    .danger(d.confirming),
                )
                .into_any_element(),
        )
    }
}
