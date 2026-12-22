//! Review the union of two trees. Only missing items are selected by default.
//! Each approved direction uses the ordinary copy queue and its overwrite checks.
use super::*;
use crate::components::ButtonVariant;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, PartialEq, Eq)]
struct Row {
    relative: PathBuf,
    sides: [Option<Item>; 2],
}
impl Row {
    fn default_source(&self) -> Option<usize> {
        match self.sides {
            [Some(_), None] => Some(0),
            [None, Some(_)] => Some(1),
            _ => None,
        }
    }
}
struct ReviewPlan {
    rows: Vec<Row>,
    skipped: usize,
    free: [Option<u64>; 2],
}
type Batches = BTreeMap<(usize, PathBuf), Vec<PathBuf>>;
impl ReviewPlan {
    fn totals(&self, choices: &[Option<usize>]) -> [u64; 2] {
        let mut totals = [0u64; 2];
        for (row, choice) in self.rows.iter().zip(choices) {
            if let Some(side) = *choice
                && let Some(item) = &row.sides[side]
            {
                totals[1 - side] = totals[1 - side].saturating_add(item.bytes);
            }
        }
        totals
    }
    fn fits(&self, choices: &[Option<usize>]) -> bool {
        self.totals(choices)
            .into_iter()
            .zip(self.free)
            .all(|(bytes, free)| free.is_none_or(|n| n >= bytes))
    }
    fn batches(&self, roots: &[PathBuf; 2], choices: &[Option<usize>]) -> Batches {
        let mut batches = BTreeMap::new();
        for (row, choice) in self.rows.iter().zip(choices) {
            if let Some(side) = *choice
                && let Some(item) = &row.sides[side]
            {
                let dest = roots[1 - side].join(row.relative.parent().unwrap_or(Path::new("")));
                batches
                    .entry((side, dest))
                    .or_insert_with(Vec::new)
                    .push(item.path.clone());
            }
        }
        batches
    }
}

fn inspect(
    roots: &[PathBuf; 2],
    rules: &[Wildcard],
    token: &Weak<()>,
) -> Result<ReviewPlan, String> {
    let resolve = |p: &Path| {
        p.canonicalize()
            .map_err(|e| format!("{}: {e}", p.display()))
    };
    let a = resolve(&roots[0])?;
    let b = resolve(&roots[1])?;
    if a.starts_with(&b) || b.starts_with(&a) {
        return Err("Choose separate folders that do not contain one another.".into());
    }
    #[cfg(target_os = "linux")]
    for m in arke_platform::linux::mounts::mounts() {
        if [&a, &b]
            .iter()
            .any(|root| m.point != **root && m.point.starts_with(root))
        {
            return Err(format!(
                "Compare nested mounts separately: {}",
                m.point.display()
            ));
        }
    }
    let mut pending = vec![PathBuf::new()];
    let mut rows = Vec::new();
    let mut skipped = 0;
    let cancel = AtomicBool::new(false);
    while let Some(rel) = pending.pop() {
        let dirs = roots.each_ref().map(|p| p.join(&rel));
        let mut names = BTreeSet::new();
        for dir in &dirs {
            for entry in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
                if token.strong_count() == 0 {
                    return Err("Cancelled".into());
                }
                names.insert(entry.map_err(|e| e.to_string())?.file_name());
            }
        }
        let mut sources: [Vec<PathBuf>; 2] = Default::default();
        for name in names {
            if token.strong_count() == 0 {
                return Err("Cancelled".into());
            }
            let relative = rel.join(&name);
            if excluded(rules, &relative) {
                skipped += 1;
                continue;
            }
            let paths = dirs.each_ref().map(|d| d.join(&name));
            let kind = |path: &Path| match fs::symlink_metadata(path) {
                Ok(m) if m.is_file() || m.is_dir() => Ok(Some(m.is_dir())),
                Ok(_) => Err(format!(
                    "Exclude links or special files before syncing: {}",
                    relative.display()
                )),
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(format!("{}: {e}", path.display())),
            };
            let pair = [kind(&paths[0])?, kind(&paths[1])?];
            match pair {
                [Some(true), Some(true)] => {
                    pending.push(relative);
                    continue;
                }
                [Some(false), Some(false)] => {
                    let diff =
                        arke_core::verify::compare(&paths[0], &paths[1], &cancel, &mut |_| {
                            if token.strong_count() == 0 {
                                cancel.store(true, Ordering::Relaxed)
                            }
                        });
                    if diff.is_empty() {
                        continue;
                    }
                    if diff.iter().any(|d| {
                        !matches!(
                            d.problem,
                            arke_core::verify::Problem::Content | arke_core::verify::Problem::Size
                        )
                    }) {
                        return Err(format!("Cannot compare {}", relative.display()));
                    }
                }
                [Some(_), Some(_)] => {
                    return Err(format!(
                        "File and folder have the same name: {}",
                        relative.display()
                    ));
                }
                [None, None] => return Err("The folders changed. Preview again.".into()),
                _ => {}
            }
            for (side, path) in paths.into_iter().enumerate() {
                if pair[side].is_some() {
                    sources[side].push(path);
                }
            }
        }
        let mut by_name: BTreeMap<PathBuf, [Option<Item>; 2]> = BTreeMap::new();
        for (side, paths) in sources.into_iter().enumerate() {
            if paths.is_empty() {
                continue;
            }
            let plan = scan(paths, &dirs[1 - side], token, rules)?;
            skipped += plan.skipped;
            for item in plan.items {
                let relative = rel.join(item.path.file_name().unwrap());
                by_name.entry(relative).or_default()[side] = Some(item);
            }
        }
        rows.extend(
            by_name
                .into_iter()
                .map(|(relative, sides)| Row { relative, sides }),
        );
    }
    Ok(ReviewPlan {
        rows,
        skipped,
        free: roots.each_ref().map(|root| capacity(root)),
    })
}

pub(in crate::workspace) struct Review {
    pub(in crate::workspace) focus: FocusHandle,
    restore: FocusHandle,
    views: [Entity<Explorer>; 2],
    roots: [PathBuf; 2],
    patterns: Vec<String>,
    token: Arc<()>,
    plan: Option<ReviewPlan>,
    choices: Vec<Option<usize>>,
    checking: bool,
    error: Option<String>,
}
impl Review {
    fn allowed(&self) -> bool {
        !self.checking
            && self.error.is_none()
            && self.choices.iter().any(Option::is_some)
            && self
                .plan
                .as_ref()
                .is_some_and(|plan| plan.fits(&self.choices))
    }
}

impl Workspace {
    pub(in crate::workspace) fn start_two_way(
        &mut self,
        ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tab = &self.tabs[ix];
        if !tab.is_split() || tab.compare.is_none() || self.two_way.is_some() {
            return;
        }
        let views = [tab.panes[0].view.clone(), tab.panes[1].view.clone()];
        let [Some(a), Some(b)] = views
            .each_ref()
            .map(|v| v.read(cx).current_path().map(PathBuf::from))
        else {
            return;
        };
        let store = crate::settings::SettingsStore::global(cx);
        let patterns = store
            .read(cx)
            .settings
            .folder_pairs
            .iter()
            .find(|p| p.matches(&a, &b))
            .map(|p| p.exclude.clone())
            .unwrap_or_default();
        let restore = window.focused(cx).unwrap_or_else(|| self.focus_handle(cx));
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        self.two_way = Some(Review {
            focus,
            restore,
            views,
            roots: [a, b],
            patterns,
            token: Arc::new(()),
            plan: None,
            choices: Vec::new(),
            checking: false,
            error: None,
        });
        self.scan_both(window, cx);
    }
    fn close_both(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(d) = self.two_way.take() {
            window.focus(&d.restore, cx);
            cx.notify();
        }
    }
    fn scan_both(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(d) = self.two_way.as_mut() else {
            return;
        };
        if d.plan.is_some() {
            if !d.allowed() {
                return;
            }
            d.checking = true;
        }
        let token = Arc::downgrade(&d.token);
        let roots = d.roots.clone();
        let rules = d
            .patterns
            .iter()
            .map(|p| Wildcard::new(p))
            .collect::<Vec<_>>();
        let work = cx.background_executor().spawn(async move {
            let result = inspect(&roots, &rules, &token);
            (result, token, rules)
        });
        cx.spawn_in(window, async move |this, cx| {
            let (result, token, rules) = work.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let Some(d) = this
                    .two_way
                    .as_mut()
                    .filter(|d| Weak::ptr_eq(&token, &Arc::downgrade(&d.token)))
                else {
                    return;
                };
                cx.notify();
                d.checking = false;
                let plan = match result {
                    Ok(plan) => plan,
                    Err(e) => {
                        d.error = Some(e);
                        return;
                    }
                };
                let Some(old) = &d.plan else {
                    d.choices = plan.rows.iter().map(Row::default_source).collect();
                    d.plan = Some(plan);
                    return;
                };
                let tab = &this.tabs[this.active];
                if old.rows != plan.rows
                    || !plan.fits(&d.choices)
                    || !tab.is_split()
                    || tab.compare.is_none()
                    || (0..2).any(|i| {
                        tab.panes[i].view != d.views[i]
                            || d.views[i].read(cx).current_path() != Some(d.roots[i].as_path())
                    })
                {
                    d.error = Some(
                        "Files, folders or free space changed. Cancel and preview again.".into(),
                    );
                    return;
                }
                let batches = plan.batches(&d.roots, &d.choices);
                let views = d.views.clone();
                this.close_both(window, cx);
                cx.spawn(async move |workspace, cx| {
                    for ((side, dest), sources) in batches {
                        let Ok(Some(done)) =
                            workspace.update(cx, |ws, cx| {
                                ws.locate(&views[side])?;
                                Some(views[side].update(cx, |e, cx| {
                                    e.sync_batch(sources, dest, rules.clone(), cx)
                                }))
                            })
                        else {
                            break;
                        };
                        if done.recv_async().await != Ok(true) {
                            break;
                        }
                    }
                })
                .detach();
            });
        })
        .detach();
        cx.notify();
    }

    pub(in crate::workspace) fn render_two_way(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let d = self.two_way.as_ref()?;
        let mut dialog = Dialog::new("two-way", "Two-way sync")
            .width(DialogWidth::Form)
            .key_context(CONTEXT)
            .focus_scope(&d.focus)
            .on_action(cx.listener(|this, _: &CancelSyncPreview, w, cx| this.close_both(w, cx)))
            .on_dismiss(
                cx.listener(|this, _: &gpui::MouseDownEvent, w, cx| this.close_both(w, cx)),
            );
        for (side, root) in ["Left", "Right"].iter().zip(&d.roots) {
            dialog = dialog.child(
                div()
                    .text_size(theme::fs_12())
                    .child(format!("{side}   {}", root.display())),
            );
        }
        if let Some(error) = &d.error {
            dialog = dialog.child(error_line(error.clone()));
        } else if let Some(plan) = &d.plan {
            if !d.patterns.is_empty() {
                dialog = dialog.child(format!(
                    "{} excluded · {}",
                    plan.skipped,
                    d.patterns.join(", ")
                ));
            }
            if plan.rows.is_empty() {
                dialog = dialog.child("No differences to copy.");
            } else {
                let rows = plan.rows.iter().enumerate().map(|(ix, row)| {
                    let mut line = div().flex().items_center().gap(theme::s_4());
                    let conflict = row.default_source().is_none();
                    let sizes = row.sides.each_ref().map(|item| {
                        item.as_ref()
                            .map_or_else(|| "Missing".to_owned(), |i| format_size(i.bytes))
                    });
                    line = line.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(row.relative.display().to_string())
                            .child(
                                div()
                                    .text_size(theme::fs_12())
                                    .text_color(if conflict {
                                        theme::diff_changed()
                                    } else {
                                        theme::text_muted()
                                    })
                                    .child(format!("Left {} · Right {}", sizes[0], sizes[1])),
                            ),
                    );
                    for (n, (choice, label)) in
                        [(None, "Skip"), (Some(0), "To right"), (Some(1), "To left")]
                            .into_iter()
                            .enumerate()
                    {
                        if choice.is_some_and(|i: usize| row.sides[i].is_none()) {
                            continue;
                        }
                        line = line.child(
                            Button::new(("sync-choice", ix * 3 + n), label)
                                .variant(if d.choices[ix] == choice {
                                    ButtonVariant::Primary
                                } else {
                                    ButtonVariant::Standard
                                })
                                .disabled(d.checking)
                                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    if let Some(d) = this.two_way.as_mut()
                                        && !d.checking
                                        && let Some(slot) = d.choices.get_mut(ix)
                                    {
                                        *slot = choice;
                                        cx.notify();
                                    }
                                })),
                        );
                    }
                    line.py(theme::s_4())
                });
                dialog=dialog.child("Missing items are selected, including hidden files. Choose a direction for conflicts or leave them skipped. No deletions.")
                    .child(div().id("two-way-list").max_h((window.viewport_size().height*0.32).min(theme::scaled_px(310.))).overflow_y_scroll().children(rows));
                let [l, r] = plan.totals(&d.choices);
                dialog = dialog.child(format!(
                    "To left {}   ·   To right {}",
                    format_size(l),
                    format_size(r)
                ));
                if !plan.fits(&d.choices) {
                    dialog = dialog.child(error_line("Not enough space for the selected items."));
                }
            }
        } else {
            dialog = dialog.child("Comparing files and subfolders…");
        }
        Some(
            dialog
                .buttons(DialogButtons::new(
                    Button::new("two-way-cancel", "Cancel").on_click(
                        cx.listener(|this, _: &ClickEvent, w, cx| this.close_both(w, cx)),
                    ),
                    Button::new(
                        "two-way-copy",
                        if d.checking {
                            "Checking…"
                        } else {
                            "Copy selected"
                        },
                    )
                    .disabled(!d.allowed())
                    .on_click(cx.listener(|this, _: &ClickEvent, w, cx| this.scan_both(w, cx))),
                ))
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_directions_skip_conflicts_and_exclusions_until_approved() {
        let temp = tempfile::tempdir().unwrap();
        let roots = ["left", "right"].map(|p| temp.path().join(p));
        for (i, root) in roots.iter().enumerate() {
            fs::create_dir_all(root.join("shared")).unwrap();
            fs::write(root.join("equal"), b"same").unwrap();
            fs::write(root.join("conflict"), [i as u8]).unwrap();
            fs::write(root.join("ignored.tmp"), [i as u8]).unwrap();
            fs::write(root.join(format!("shared/{i}")), b"test").unwrap();
        }
        let rules = [Wildcard::new("*.tmp")];
        let token = Arc::new(());
        let inspect_now = || inspect(&roots, &rules, &Arc::downgrade(&token)).unwrap();
        let mut plan = inspect_now();
        assert_eq!(plan.rows.len(), 3);
        assert_eq!(plan.skipped, 1);
        assert_eq!(plan.rows, inspect_now().rows);
        let mut choices = plan
            .rows
            .iter()
            .map(Row::default_source)
            .collect::<Vec<_>>();
        assert_eq!(choices, [None, Some(0), Some(1)]);
        assert_eq!(plan.totals(&choices), [4, 4]);
        let batches = plan.batches(&roots, &choices);
        assert_eq!(batches.len(), 2);
        assert_eq!(
            batches[&(0, roots[1].join("shared"))],
            [roots[0].join("shared/0")]
        );
        assert_eq!(
            batches[&(1, roots[0].join("shared"))],
            [roots[1].join("shared/1")]
        );
        choices[0] = Some(1);
        assert_eq!(plan.totals(&choices), [5, 4]);
        plan.free = [Some(4), Some(4)];
        assert!(!plan.fits(&choices));
        assert_eq!(fs::read(roots[0].join("conflict")).unwrap(), [0]);
        fs::write(roots[1].join("conflict"), [0]).unwrap();
        assert_ne!(plan.rows, inspect_now().rows);
    }

    #[test]
    fn refuses_overlapping_roots_and_type_conflicts() {
        let tmp = tempfile::tempdir().unwrap();
        let a = tmp.path().join("one");
        let b = tmp.path().join("two");
        fs::create_dir_all(a.join("same")).unwrap();
        fs::create_dir(&b).unwrap();
        fs::write(b.join("same"), b"untouched").unwrap();
        let token = Arc::new(());
        for roots in [[a.clone(), a.join("same")], [a, b]] {
            assert!(inspect(&roots, &[], &Arc::downgrade(&token)).is_err());
        }
    }
}
