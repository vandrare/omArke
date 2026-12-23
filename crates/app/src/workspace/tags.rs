use super::Workspace;
use crate::{
    components::{Button, Checkbox, Dialog, DialogButtons, DialogWidth, error_line, field},
    folder_tags::{COLORS, SYMBOLS, Tag},
    settings::SettingsStore,
    text_input::{InputEvent, TextInput},
    theme,
};
use gpui::{
    AnyElement, App, ClickEvent, Context, Entity, FocusHandle, Focusable, KeyBinding, Subscription,
    Window, actions, div, prelude::*,
};
use std::{collections::BTreeSet, path::PathBuf};

actions!(workspace, [CancelTags]);
pub(super) fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", CancelTags, Some("FolderTags"))]);
}
struct Editing {
    index: usize,
    icon: usize,
    custom_icon: Option<crate::custom_icons::Assignment>,
    picking: bool,
    color: usize,
    name: Entity<TextInput>,
    removing: bool,
}
pub(super) struct Panel {
    pub(super) focus: FocusHandle,
    restore: FocusHandle,
    original: Vec<Tag>,
    tags: Vec<Tag>,
    paths: Vec<PathBuf>,
    editing: Option<Editing>,
    error: Option<String>,
    filter: BTreeSet<usize>,
    query: Entity<TextInput>,
    _input: Subscription,
}
fn results(tags: &[Tag], filter: &BTreeSet<usize>, query: &str) -> BTreeSet<PathBuf> {
    let query = query.trim().to_lowercase();
    tags.iter()
        .enumerate()
        .filter(|(i, _)| filter.is_empty() || filter.contains(i))
        .flat_map(|(_, t)| &t.paths)
        .filter(|p| {
            filter.iter().all(|i| tags[*i].paths.contains(*p))
                && p.to_string_lossy().to_lowercase().contains(&query)
        })
        .cloned()
        .collect()
}
impl Workspace {
    pub(super) fn open_tags(
        &mut self,
        paths: Vec<PathBuf>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tags = SettingsStore::global(cx)
            .read(cx)
            .settings
            .folder_tags
            .clone();
        let query = cx.new(|cx| TextInput::new("Filter tagged folders by path", cx).key_stop());
        let input = cx.subscribe(&query, |_, _, _: &InputEvent, cx| cx.notify());
        let restore = w.focused(cx).unwrap_or_else(|| self.focus_handle(cx));
        let focus = cx.focus_handle();
        w.focus(&focus, cx);
        self.tags = Some(Panel {
            focus,
            restore,
            original: tags.clone(),
            tags,
            paths,
            editing: None,
            error: None,
            filter: BTreeSet::new(),
            query,
            _input: input,
        });
        cx.notify();
    }
    fn close_tags(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(d) = &mut self.tags {
            if d.editing.take().is_some() {
                d.error = None;
                w.focus(&d.focus, cx);
            } else {
                w.focus(&d.restore, cx);
                self.tags = None;
            }
            cx.notify();
        }
    }
    fn edit_tag(&mut self, index: usize, w: &mut Window, cx: &mut Context<Self>) {
        let Some(d) = &mut self.tags else { return };
        let tag = d.tags.get(index);
        let name = cx.new(|cx| TextInput::new("Tag name", cx).key_stop());
        if let Some(tag) = tag {
            name.update(cx, |n, cx| {
                n.set_text(tag.name.clone(), cx);
                n.select_all_text(cx)
            });
        }
        w.focus(&name.read(cx).focus_handle(cx), cx);
        d.editing = Some(Editing {
            index,
            custom_icon: tag.and_then(|t| t.custom_icon.clone()),
            picking: false,
            icon: tag.map_or(0, |t| t.icon % SYMBOLS.len()),
            color: tag.map_or(0, |t| t.color % COLORS.len()),
            name,
            removing: false,
        });
        d.error = None;
        cx.notify();
    }
    fn pick_tag_icon(&mut self, cx: &mut Context<Self>) {
        let Some(e) = self.tags.as_mut().and_then(|d| d.editing.as_mut()) else {
            return;
        };
        if e.picking {
            return;
        }
        e.picking = true;
        // The name entity identifies this edit even if the same tag is reopened.
        let edit = e.name.entity_id();
        let color = crate::custom_icons::rgb(crate::folder_tags::color(e.color));
        let task = cx.background_executor().spawn(async move {
            crate::custom_icons::pick(crate::custom_icons::Target::Tag, color)
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                let Some(d) = &mut this.tags else { return };
                let Some(e) = d.editing.as_mut().filter(|e| e.name.entity_id() == edit) else {
                    return;
                };
                e.picking = false;
                match result {
                    Ok(icon) => {
                        e.custom_icon = icon;
                        d.error = None;
                    }
                    Err(msg) if msg != "Cancelled" => d.error = Some(msg),
                    _ => {}
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    fn apply_tag(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(d) = &mut self.tags else { return };
        let Some(e) = &d.editing else { return };
        let name = e.name.read(cx).committed_text().trim().to_owned();
        if e.removing {
            d.tags.remove(e.index);
            d.filter.clear();
        } else if name.is_empty()
            || name.chars().count() > 32
            || name.contains(char::is_control)
            || d.tags
                .iter()
                .enumerate()
                .any(|(i, t)| i != e.index && t.name.to_lowercase() == name.to_lowercase())
        {
            d.error = Some("Use a unique name of 1–32 characters.".into());
            cx.notify();
            return;
        } else if let Some(tag) = d.tags.get_mut(e.index) {
            tag.name = name;
            tag.icon = e.icon;
            tag.custom_icon = e.custom_icon.clone();
            tag.color = e.color;
        } else {
            d.tags.push(Tag {
                name,
                icon: e.icon,
                custom_icon: e.custom_icon.clone(),
                color: e.color,
                paths: d.paths.iter().cloned().collect(),
            });
        }
        self.close_tags(w, cx);
    }
    fn save_tags(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(d) = &mut self.tags else { return };
        let store = SettingsStore::global(cx);
        if store.read(cx).settings.folder_tags != d.original {
            d.error =
                Some("Tags changed elsewhere. Cancel and reopen to load the latest tags.".into());
            cx.notify();
            return;
        }
        store.update(cx, |s, cx| s.update(|s| s.folder_tags = d.tags.clone(), cx));
        self.close_tags(w, cx);
    }
    pub(super) fn render_tags(&self, w: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let d = self.tags.as_ref()?;
        let browse = d.paths.is_empty();
        let mut dialog = Dialog::new(
            "folder-tags-panel",
            if d.editing.is_some() {
                "Customize tag"
            } else if browse {
                "Tagged folders"
            } else {
                "Folder tags"
            },
        )
        .width(DialogWidth::Form)
        .key_context("FolderTags")
        .focus_scope(&d.focus)
        .on_action(cx.listener(|s, _: &CancelTags, w, cx| s.close_tags(w, cx)))
        .on_dismiss(cx.listener(|s, _: &gpui::MouseDownEvent, w, cx| s.close_tags(w, cx)));
        let cancel = Button::new("tag-cancel", "Cancel")
            .on_click(cx.listener(|s, _: &ClickEvent, w, cx| s.close_tags(w, cx)));
        if let Some(error) = &d.error {
            dialog = dialog.child(error_line(error.clone()));
        }
        if let Some(e) = &d.editing {
            if e.removing {
                let t = &d.tags[e.index];
                dialog=dialog.child(format!("Remove the tag “{}” from {} folders? The folders and their contents will stay in place.",t.name,t.paths.len()));
            } else {
                dialog = dialog.child("Name").child(field(&e.name, w, cx)).child(
                    div()
                        .flex()
                        .items_center()
                        .gap(theme::s_8())
                        .child(crate::folder_tags::glyph(
                            e.icon,
                            e.custom_icon.as_ref(),
                            e.color,
                            theme::s_32(),
                        ))
                        .child(
                            Button::new("change-tag-icon", "Change icon…")
                                .in_row()
                                .key_stop()
                                .disabled(e.picking)
                                .on_click(
                                    cx.listener(|s, _: &ClickEvent, _, cx| s.pick_tag_icon(cx)),
                                ),
                        )
                        .when(e.custom_icon.is_some(), |row| {
                            row.child(
                                Button::new("reset-tag-icon", "Use preset")
                                    .disabled(e.picking)
                                    .in_row()
                                    .key_stop()
                                    .on_click(cx.listener(|s, _: &ClickEvent, _, cx| {
                                        if let Some(e) =
                                            s.tags.as_mut().and_then(|d| d.editing.as_mut())
                                        {
                                            e.custom_icon = None;
                                            cx.notify();
                                        }
                                    })),
                            )
                        }),
                );
                let mut icons = div().flex().flex_wrap().gap(theme::s_4());
                for (i, (icon, _)) in SYMBOLS.iter().enumerate() {
                    icons = icons.child(
                        Button::new(
                            ("tag-icon", i),
                            if e.custom_icon.is_none() && i == e.icon {
                                "✓"
                            } else {
                                ""
                            },
                        )
                        .icon(*icon)
                        .disabled(e.picking)
                        .key_stop()
                        .on_click(cx.listener(
                            move |s, _: &ClickEvent, _, cx| {
                                if let Some(e) = s.tags.as_mut().and_then(|d| d.editing.as_mut()) {
                                    e.icon = i;
                                    e.custom_icon = None;
                                    cx.notify();
                                }
                            },
                        )),
                    );
                }
                dialog = dialog.child(icons).child("Color");
                let mut colors = div().flex().flex_wrap().gap(theme::s_4());
                for (i, (name, color)) in COLORS.iter().enumerate() {
                    colors = colors.child(
                        div()
                            .id(("tag-color", i))
                            .flex()
                            .items_center()
                            .gap(theme::s_4())
                            .px(theme::s_8())
                            .py(theme::s_4())
                            .rounded(theme::r_4())
                            .cursor_pointer()
                            .when(i == e.color, |d| {
                                d.bg(theme::signal_wash())
                                    .border_1()
                                    .border_color(theme::signal())
                            })
                            .child(div().size(theme::s_12()).rounded_full().bg(if i == 0 {
                                theme::signal()
                            } else {
                                gpui::rgb(*color)
                            }))
                            .child(*name)
                            .on_click(cx.listener(move |s, _: &ClickEvent, _, cx| {
                                if let Some(e) = s.tags.as_mut().and_then(|d| d.editing.as_mut()) {
                                    e.color = i;
                                    cx.notify();
                                }
                            })),
                    );
                }
                dialog = dialog.child(colors);
                if e.index < d.tags.len() {
                    dialog = dialog.child(
                        Button::new("delete-tag", "Remove tag…")
                            .disabled(e.picking)
                            .on_click(cx.listener(|s, _: &ClickEvent, _, cx| {
                                if let Some(d) = &mut s.tags {
                                    if let Some(e) = &mut d.editing {
                                        e.removing = true;
                                        d.error = None;
                                        cx.notify();
                                    }
                                }
                            })),
                    );
                }
            }
            return Some(
                dialog
                    .buttons(DialogButtons::new(
                        cancel,
                        Button::new("apply-tag", if e.removing { "Remove tag" } else { "Apply" })
                            .disabled(e.picking)
                            .on_click(cx.listener(|s, _: &ClickEvent, w, cx| s.apply_tag(w, cx))),
                    ))
                    .into_any_element(),
            );
        }
        let count = d.tags.len();
        let add = Button::new("new-tag", "New tag")
            .key_stop()
            .on_click(cx.listener(move |s, _: &ClickEvent, w, cx| s.edit_tag(count, w, cx)));
        let title = if browse {
            "Select tags to match all of them".to_string()
        } else if d.paths.len() == 1 {
            d.paths[0].display().to_string()
        } else {
            format!("{} folders selected", d.paths.len())
        };
        dialog = dialog.child(
            div()
                .flex()
                .items_center()
                .gap(theme::s_8())
                .child(div().flex_1().min_w_0().truncate().child(title))
                .child(add),
        );
        let mut list = div()
            .id("tags-list")
            .max_h(
                (w.viewport_size().height * if browse { 0.25 } else { 0.46 })
                    .min(theme::scaled_px(360.)),
            )
            .overflow_y_scroll();
        for (i, t) in d.tags.iter().enumerate() {
            let matches = d.paths.iter().filter(|p| t.paths.contains(*p)).count();
            let checked = if browse {
                d.filter.contains(&i)
            } else {
                matches == d.paths.len()
            };
            let label = if browse {
                format!("{} ({})", t.name, t.paths.len())
            } else if matches > 0 && !checked {
                format!("{} (some)", t.name)
            } else {
                t.name.clone()
            };
            let weak = cx.weak_entity();
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(theme::s_8())
                    .py(theme::s_4())
                    .child(t.glyph())
                    .child(
                        div().flex_1().min_w_0().child(
                            Checkbox::new(("tag-check", i), label, checked)
                                .key_stop()
                                .on_toggle(move |on, _, cx| {
                                    let _ = weak.update(cx, |s, cx| {
                                        if let Some(d) = &mut s.tags {
                                            if browse {
                                                if on {
                                                    d.filter.insert(i);
                                                } else {
                                                    d.filter.remove(&i);
                                                }
                                            } else {
                                                d.tags[i].toggle(&d.paths);
                                            }
                                            cx.notify();
                                        }
                                    });
                                }),
                        ),
                    )
                    .child(Button::new(("tag-edit", i), "Edit").in_row().on_click(
                        cx.listener(move |s, _: &ClickEvent, w, cx| s.edit_tag(i, w, cx)),
                    )),
            );
        }
        dialog = dialog.child(list);
        if browse {
            let found = results(&d.tags, &d.filter, d.query.read(cx).text());
            dialog = dialog.child(field(&d.query, w, cx));
            let mut folders = div()
                .id("tag-results")
                .max_h(w.viewport_size().height * 0.22)
                .overflow_y_scroll();
            if found.is_empty() {
                folders = folders.child(if d.tags.iter().all(|t| t.paths.is_empty()) {
                    "Right-click a folder and choose Folder tags… to get started."
                } else {
                    "No folders match these filters."
                });
            }
            for (i, path) in found.into_iter().enumerate() {
                let target = path.clone();
                folders =
                    folders.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(theme::s_8())
                            .py(theme::s_4())
                            .child(
                                div()
                                    .id(("tag-folder", i))
                                    .flex_1()
                                    .min_w_0()
                                    .cursor_pointer()
                                    .hover(|d| d.text_color(theme::signal()))
                                    .child(path.display().to_string())
                                    .on_click(cx.listener(move |s, _: &ClickEvent, w, cx| {
                                        s.close_tags(w, cx);
                                        s.open_clicked(target.clone(), Default::default(), w, cx);
                                    })),
                            )
                            .child(Button::new(("retag", i), "Tags…").in_row().on_click(
                                cx.listener(move |s, _: &ClickEvent, _, cx| {
                                    if let Some(d) = &mut s.tags {
                                        d.paths = vec![path.clone()];
                                        cx.notify();
                                    }
                                }),
                            )),
                    );
            }
            if d.tags == d.original {
                dialog = dialog.child(folders);
            } else {
                dialog = dialog.child("Save your changes before opening a folder.");
            }
        }
        Some(
            dialog
                .buttons(DialogButtons::new(
                    cancel,
                    Button::new(
                        "save-tags",
                        if browse && d.tags == d.original {
                            "Done"
                        } else {
                            "Save tags"
                        },
                    )
                    .on_click(cx.listener(|s, _: &ClickEvent, w, cx| s.save_tags(w, cx))),
                ))
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folder_tags_search_combines_paths_and_tags() {
        let mut tags = crate::folder_tags::defaults();
        tags[0].toggle(&["/Work/Design".into(), "/Work/Plans".into()]);
        tags[1].toggle(&["/Work/Design".into(), "/Personal".into()]);
        assert_eq!(results(&tags, &BTreeSet::new(), "").len(), 3);
        assert_eq!(
            results(&tags, &BTreeSet::from([0, 1]), "WORK"),
            BTreeSet::from(["/Work/Design".into()])
        );
        assert!(results(&tags, &BTreeSet::from([0, 1]), "plans").is_empty());
    }
}
