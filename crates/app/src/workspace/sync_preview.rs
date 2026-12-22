//! One-way sync uses the ordinary copy queue, including its conflict prompts.
use super::Workspace;
pub(super) mod two_way;
use crate::{
    components::{Button, Checkbox, Dialog, DialogButtons, DialogWidth, error_line},
    explorer::Explorer,
    theme,
};
use arke_core::{
    format::format_size,
    wildcard::{Wildcard, excluded},
};
use gpui::{
    AnyElement, App, ClickEvent, Context, Entity, FocusHandle, Focusable, KeyBinding, Window,
    actions, div, prelude::*,
};
use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    io,
    path::{Path, PathBuf},
    sync::{Arc, Weak},
};

actions!(workspace, [CancelSyncPreview]);
const CONTEXT: &str = "SyncPreview";
pub(super) fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", CancelSyncPreview, Some(CONTEXT))]);
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Item {
    path: PathBuf,
    bytes: u64,
    files: usize,
    conflicts: usize,
    folder: bool,
    stamp: u64,
}
struct Plan {
    skipped: usize,
    items: Vec<Item>,
    available: Option<u64>,
}

fn capacity(dest: &Path) -> Option<u64> {
    #[cfg(target_os = "linux")]
    return arke_platform::linux::mounts::space(dest).map(|s| s.0);
    #[cfg(not(target_os = "linux"))]
    {
        let _ = dest;
        None
    }
}

// Take a deterministic metadata snapshot. Recheck it before handing the approved paths
// to the copy engine. Never follow links into another tree during the space estimate.
fn scan(
    sources: Vec<PathBuf>,
    dest: &Path,
    token: &Weak<()>,
    rules: &[Wildcard],
) -> Result<Plan, String> {
    let target = dest
        .canonicalize()
        .map_err(|e| format!("Cannot open destination: {e}"))?;
    if !target.is_dir() {
        return Err("Destination is no longer a folder.".into());
    }
    #[cfg(target_os = "linux")]
    let mounts = arke_platform::linux::mounts::mounts();
    let mut items = Vec::new();
    let mut skipped = 0;
    for path in sources {
        if excluded(rules, &path) {
            skipped += 1;
            continue;
        }
        let name = path
            .file_name()
            .ok_or("Choose files or folders inside the source folder.")?;
        let real = path
            .canonicalize()
            .map_err(|e| format!("{}: {e}", path.display()))?;
        if target.starts_with(&real) || real.parent() == Some(target.as_path()) {
            return Err(
                "Choose a destination outside the selected folders and different from the source."
                    .into(),
            );
        }
        #[cfg(target_os = "linux")]
        if mounts
            .iter()
            .any(|m| m.point != real && m.point.starts_with(&real))
        {
            return Err(format!(
                "Select nested mounts separately: {}",
                path.display()
            ));
        }
        let mut stack = vec![(path.clone(), dest.join(name))];
        let mut item = Item {
            path,
            bytes: 0,
            files: 0,
            conflicts: 0,
            folder: false,
            stamp: 0,
        };
        let mut stamp = DefaultHasher::new();
        target.hash(&mut stamp);
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let root = fs::metadata(&target).map_err(|e| e.to_string())?;
            (root.dev(), root.ino()).hash(&mut stamp);
        }
        while let Some((from, to)) = stack.pop() {
            if token.strong_count() == 0 {
                return Err("Cancelled".into());
            }
            if excluded(rules, &from) {
                skipped += 1;
                continue;
            }
            let meta =
                fs::symlink_metadata(&from).map_err(|e| format!("{}: {e}", from.display()))?;
            if !(meta.is_file() || meta.is_dir()) {
                return Err(format!(
                    "Links and special files cannot be synced: {}",
                    from.display()
                ));
            }
            let record = |p: &Path, m: &fs::Metadata, h: &mut DefaultHasher| {
                p.hash(h);
                m.is_dir().hash(h);
                m.len().hash(h);
                m.modified().ok().hash(h);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::MetadataExt;
                    (m.dev(), m.ino(), m.ctime(), m.ctime_nsec()).hash(h);
                }
            };
            record(&from, &meta, &mut stamp);
            match fs::symlink_metadata(&to) {
                Ok(existing) => {
                    if !(existing.is_file() && meta.is_file() || existing.is_dir() && meta.is_dir())
                    {
                        return Err(format!(
                            "Incompatible destination or link: {}",
                            to.display()
                        ));
                    }
                    record(&to, &existing, &mut stamp);
                    if meta.is_file() {
                        item.conflicts += 1;
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(format!("{}: {e}", to.display())),
            }
            if meta.is_dir() {
                item.folder = true;
                let mut names = fs::read_dir(&from)
                    .and_then(|dir| {
                        dir.map(|e| e.map(|e| e.file_name()))
                            .collect::<io::Result<Vec<_>>>()
                    })
                    .map_err(|e| format!("{}: {e}", from.display()))?;
                names.sort();
                stack.extend(names.into_iter().map(|n| (from.join(&n), to.join(n))));
            } else {
                item.files += 1;
                item.bytes = item.bytes.saturating_add(meta.len());
            }
        }
        item.stamp = stamp.finish();
        items.push(item);
    }
    Ok(Plan {
        skipped,
        items,
        available: capacity(dest),
    })
}

pub(super) struct Preview {
    pub(super) focus: FocusHandle,
    restore: FocusHandle,
    source: Entity<Explorer>,
    from: PathBuf,
    dest: PathBuf,
    direction: &'static str,
    patterns: Vec<String>,
    token: Arc<()>,
    plan: Option<Plan>,
    checked: Vec<bool>,
    error: Option<String>,
    checking: bool,
}

impl Preview {
    fn selected(&self) -> impl Iterator<Item = &Item> {
        self.plan
            .iter()
            .flat_map(|plan| plan.items.iter())
            .zip(&self.checked)
            .filter_map(|(item, on)| on.then_some(item))
    }
    fn bytes(&self) -> u64 {
        self.selected().fold(0u64, |n, i| n.saturating_add(i.bytes))
    }
    fn allowed(&self) -> bool {
        !self.checking
            && self.error.is_none()
            && self.selected().next().is_some()
            && self
                .plan
                .as_ref()
                .and_then(|p| p.available)
                .is_none_or(|free| free >= self.bytes())
    }
}

impl Workspace {
    pub(super) fn preview_sync(
        &mut self,
        source: Entity<Explorer>,
        sources: Vec<PathBuf>,
        dest: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((tab, pane)) = self.locate(&source) else {
            return;
        };
        let Some(from) = source.read(cx).current_path().map(PathBuf::from) else {
            return;
        };
        if self.sync_preview.is_some() || self.tabs[tab].compare.is_none() || sources.is_empty() {
            return;
        }
        let focus = cx.focus_handle();
        let restore = window.focused(cx).unwrap_or_else(|| self.focus_handle(cx));
        window.focus(&focus, cx);
        let store = crate::settings::SettingsStore::global(cx);
        let patterns = store
            .read(cx)
            .settings
            .folder_pairs
            .iter()
            .find(|p| p.matches(&from, &dest))
            .map(|p| p.exclude.clone())
            .unwrap_or_default();
        self.sync_preview = Some(Preview {
            patterns,
            focus,
            restore,
            source,
            from,
            dest,
            direction: if pane == 0 {
                "Left → Right"
            } else {
                "Right → Left"
            },
            token: Arc::new(()),
            plan: None,
            checked: Vec::new(),
            error: None,
            checking: false,
        });
        self.scan_sync(sources, window, cx);
    }

    fn scan_sync(&mut self, sources: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dialog) = self.sync_preview.as_ref() else {
            return;
        };
        let token = Arc::downgrade(&dialog.token);
        let dest = dialog.dest.clone();
        let rules = dialog
            .patterns
            .iter()
            .map(|s| Wildcard::new(s))
            .collect::<Vec<_>>();
        let work = cx.background_executor().spawn(async move {
            let result = scan(sources, &dest, &token, &rules);
            (token, result, rules)
        });
        cx.spawn_in(window, async move |this, cx| {
            let (token, result, rules) = work.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let Some(dialog) = this
                    .sync_preview
                    .as_mut()
                    .filter(|d| Weak::ptr_eq(&Arc::downgrade(&d.token), &token))
                else {
                    return;
                };
                cx.notify();
                let plan = match result {
                    Err(e) => {
                        dialog.error = Some(e);
                        dialog.checking = false;
                        return;
                    }
                    Ok(plan) => plan,
                };
                if !dialog.checking {
                    dialog.checked = vec![true; plan.items.len()];
                    dialog.plan = Some(plan);
                    return;
                }
                dialog.checking = false;
                if !dialog.selected().eq(plan.items.iter())
                    || plan.available.is_some_and(|free| free < dialog.bytes())
                {
                    dialog.error =
                        Some("Files or available space changed. Cancel and preview again.".into());
                    return;
                }
                let dest = dialog.dest.clone();
                let source = dialog.source.clone();
                let from = dialog.from.clone();
                let valid = this.locate(&source).is_some_and(|(tab, pane)| {
                    let t = &this.tabs[tab];
                    tab == this.active
                        && t.compare.is_some()
                        && t.is_split()
                        && source.read(cx).current_path() == Some(from.as_path())
                        && t.panes[1 - pane].view.read(cx).current_path() == Some(dest.as_path())
                });
                if !valid {
                    this.sync_preview.as_mut().unwrap().error =
                        Some("The compared folders changed. Cancel and start again.".into());
                    return;
                }
                this.close_sync(window, cx);
                let paths = plan.items.into_iter().map(|i| i.path).collect();
                source.update(cx, |e, cx| e.sync_filtered(paths, dest, rules, cx));
            });
        })
        .detach();
        cx.notify();
    }

    fn close_sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(d) = self.sync_preview.take() {
            window.focus(&d.restore, cx);
            cx.notify();
        }
    }
    fn confirm_sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dialog) = self.sync_preview.as_mut().filter(|d| d.allowed()) else {
            return;
        };
        dialog.checking = true;
        let paths = dialog.selected().map(|i| i.path.clone()).collect();
        self.scan_sync(paths, window, cx);
    }

    pub(super) fn render_sync_preview(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let d = self.sync_preview.as_ref()?;
        let mut dialog = Dialog::new("sync-preview", format!("Sync preview   {}", d.direction))
            .width(DialogWidth::Form)
            .key_context(CONTEXT)
            .focus_scope(&d.focus)
            .on_action(cx.listener(|this, _: &CancelSyncPreview, w, cx| this.close_sync(w, cx)))
            .on_dismiss(cx.listener(|this, _: &gpui::MouseDownEvent, w, cx| this.close_sync(w, cx)))
            .child(
                div()
                    .text_size(theme::fs_12())
                    .text_color(theme::text_muted())
                    .child(format!("From   {}", d.from.display())),
            )
            .child(
                div()
                    .text_size(theme::fs_12())
                    .child(format!("To        {}", d.dest.display())),
            );
        if let Some(err) = &d.error {
            dialog = dialog.child(error_line(err.clone()));
        } else if let Some(plan) = &d.plan {
            if !d.patterns.is_empty() {
                dialog = dialog.child(
                    div()
                        .text_size(theme::fs_12())
                        .text_color(theme::text_muted())
                        .child(format!(
                            "{} excluded · {}",
                            plan.skipped,
                            d.patterns.join(", ")
                        )),
                );
            }
            let rows = plan.items.iter().enumerate().map(|(ix, item)| {
                let mut detail = format_size(item.bytes);
                if item.folder {
                    let unit = if item.files == 1 { "file" } else { "files" };
                    detail = format!("{} {unit} · {detail}", item.files);
                }
                if item.conflicts > 0 {
                    detail = format!("{} existing · {detail}", item.conflicts);
                }
                let weak = cx.weak_entity();
                div()
                    .flex()
                    .items_center()
                    .gap(theme::s_8())
                    .py(theme::s_4())
                    .child(
                        div().flex_1().min_w_0().overflow_hidden().child(
                            Checkbox::new(
                                ("sync-item", ix),
                                item.path
                                    .file_name()
                                    .unwrap()
                                    .to_string_lossy()
                                    .into_owned(),
                                d.checked[ix],
                            )
                            .key_stop()
                            .disabled(d.checking)
                            .on_toggle(move |on, _, cx| {
                                let _ = weak.update(cx, |this, cx| {
                                    if let Some(d) = this.sync_preview.as_mut()
                                        && !d.checking
                                        && let Some(flag) = d.checked.get_mut(ix)
                                    {
                                        *flag = on;
                                        cx.notify();
                                    }
                                });
                            }),
                        ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(theme::fs_12())
                            .text_color(if item.conflicts > 0 {
                                theme::diff_changed()
                            } else {
                                theme::text_muted()
                            })
                            .child(detail),
                    )
            });
            let bytes = d.bytes();
            let free = plan.available.map_or_else(
                || "Free space unknown".into(),
                |n| format!("{} free", format_size(n)),
            );
            dialog = dialog
                .child(
                    div()
                        .id("sync-review-items")
                        .max_h((window.viewport_size().height * 0.32).min(theme::scaled_px(280.)))
                        .overflow_y_scroll()
                        .children(rows),
                )
                .child(format!(
                    "{} selected · {} to copy · {free}",
                    d.selected().count(),
                    format_size(bytes)
                ));
            if plan.available.is_some_and(|n| n < bytes) {
                dialog = dialog.child(error_line("Not enough space for the selected items."));
            } else {
                dialog=dialog.child(div().text_size(theme::fs_12()).text_color(theme::text_muted()).child("Folders include all contents. Existing files prompt for a choice. Destination-only files stay in place."));
            }
        } else {
            dialog = dialog.child("Checking files and destination space…");
        }
        Some(
            dialog
                .buttons(DialogButtons::new(
                    Button::new("sync-cancel", "Cancel").on_click(
                        cx.listener(|this, _: &ClickEvent, w, cx| this.close_sync(w, cx)),
                    ),
                    Button::new(
                        "sync-confirm",
                        if d.checking {
                            "Checking…"
                        } else {
                            "Copy selected"
                        },
                    )
                    .disabled(!d.allowed())
                    .on_click(cx.listener(|this, _: &ClickEvent, w, cx| this.confirm_sync(w, cx))),
                ))
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inspect(src: &Path, dest: &Path) -> Result<Plan, String> {
        let token = Arc::new(());
        scan(vec![src.to_owned()], dest, &Arc::downgrade(&token), &[])
    }

    #[test]
    fn sync_preview_excludes_nested_files_and_folders() {
        let root = tempfile::tempdir().unwrap();
        let src = root.path().join("files");
        let dest = root.path().join("dest");
        fs::create_dir_all(src.join("Cache")).unwrap();
        fs::create_dir(&dest).unwrap();
        fs::write(src.join("Cache/item"), b"ignored").unwrap();
        fs::write(src.join("item.TMP"), b"ignored").unwrap();
        fs::write(src.join("include"), b"abc").unwrap();
        let token = Arc::new(());
        let rules = [Wildcard::new("*.tmp"), Wildcard::new("cache")];
        let plan = scan(
            vec![src.clone(), root.path().join("top.tmp")],
            &dest,
            &Arc::downgrade(&token),
            &rules,
        )
        .unwrap();
        assert_eq!(plan.skipped, 3);
        assert_eq!(plan.items.len(), 1);
        assert_eq!(plan.items[0].bytes, 3);
        assert_eq!(plan.items[0].files, 1);
    }

    #[test]
    fn nested_preview_is_read_only_and_detects_changes() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        let dest = tmp.path().join("dest");
        fs::create_dir_all(src.join("inner")).unwrap();
        fs::create_dir_all(dest.join("src")).unwrap();
        fs::write(src.join("inner/new"), b"abc").unwrap();
        fs::write(src.join("old"), b"1234").unwrap();
        fs::write(dest.join("src/old"), b"original").unwrap();
        let a = inspect(&src, &dest).unwrap();
        let item = &a.items[0];
        assert_eq!((item.files, item.bytes, item.conflicts), (2, 7, 1));
        assert_eq!(a.items, inspect(&src, &dest).unwrap().items);
        assert_eq!(fs::read(dest.join("src/old")).unwrap(), b"original");
        assert!(!dest.join("src/inner").exists());
        fs::write(src.join("inner/new"), b"edited").unwrap();
        let b = inspect(&src, &dest).unwrap();
        assert_ne!(a.items, b.items);
        fs::write(dest.join("src/old"), b"updated target").unwrap();
        assert_ne!(b.items, inspect(&src, &dest).unwrap().items);
    }

    #[test]
    fn recursive_copy_conflicting_types_and_cancel_are_blocked() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        let dest = tmp.path().join("dest");
        fs::create_dir_all(src.join("child")).unwrap();
        fs::create_dir(&dest).unwrap();
        assert!(inspect(&src, tmp.path()).is_err());
        assert!(inspect(&src, &src.join("child")).is_err());
        assert!(scan(vec![src.clone()], &dest, &Weak::new(), &[]).is_err());
        fs::write(dest.join("src"), b"leave intact").unwrap();
        assert!(inspect(&src, &dest).is_err());
        assert_eq!(fs::read(dest.join("src")).unwrap(), b"leave intact");
    }

    #[cfg(unix)]
    #[test]
    fn links_on_either_side_are_refused() {
        use std::os::unix::fs::symlink;
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        let dest = tmp.path().join("dest");
        fs::create_dir(&src).unwrap();
        fs::create_dir(&dest).unwrap();
        symlink(tmp.path(), src.join("loop")).unwrap();
        assert!(inspect(&src, &dest).is_err());
        fs::write(tmp.path().join("copy"), b"test").unwrap();
        symlink(tmp.path(), dest.join("copy")).unwrap();
        assert!(inspect(&tmp.path().join("copy"), &dest).is_err());
    }
}
