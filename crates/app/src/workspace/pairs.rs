//! Named comparison pairs use the same settings store as favorite folders.
use super::Workspace;
use crate::{
    components::{Button, Dialog, DialogButtons, DialogWidth, error_line, field},
    settings::{FolderPair, SettingsStore},
    text_input::TextInput,
    theme,
};
use gpui::{
    AnyElement, App, ClickEvent, Context, Entity, FocusHandle, Focusable, KeyBinding, Window,
    actions, div, prelude::*,
};
use std::path::PathBuf;

actions!(workspace, [CancelPair]);
const CONTEXT: &str = "PairEditor";
pub(super) fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", CancelPair, Some(CONTEXT))]);
}
pub(super) struct Editor {
    focus: FocusHandle,
    restore: FocusHandle,
    paths: [PathBuf; 2],
    name: Entity<TextInput>,
    patterns: Entity<TextInput>,
    saved: bool,
    error: Option<String>,
}

fn parse_rules(text: &str) -> Result<Vec<String>, String> {
    let mut rules = Vec::new();
    for pattern in text.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        if pattern.contains('/') || pattern.contains(char::is_control) {
            return Err("Use names or wildcards without folder paths.".into());
        }
        if !rules
            .iter()
            .any(|p: &String| p.eq_ignore_ascii_case(pattern))
        {
            rules.push(pattern.to_owned());
        }
    }
    Ok(rules)
}
impl Workspace {
    pub(super) fn edit_pair(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let tab = &self.tabs[ix];
        if !tab.is_split() {
            return;
        }
        let path = |n: usize| tab.panes[n].view.read(cx).current_path().map(PathBuf::from);
        let (Some(left), Some(right)) = (path(0), path(1)) else {
            return;
        };
        let store = SettingsStore::global(cx);
        let pair = store
            .read(cx)
            .settings
            .folder_pairs
            .iter()
            .find(|p| p.matches(&left, &right))
            .cloned();
        let input = |hint: &str, value: String, cx: &mut Context<Self>| {
            let input = cx.new(|cx| TextInput::new(hint.to_owned(), cx).key_stop());
            input.update(cx, |input, cx| input.set_text(value, cx));
            input
        };
        let name = input(
            "Pair name",
            pair.as_ref().map_or_else(
                || {
                    format!(
                        "{} ↔ {}",
                        left.file_name().unwrap_or_default().to_string_lossy(),
                        right.file_name().unwrap_or_default().to_string_lossy()
                    )
                },
                |p| p.name.clone(),
            ),
            cx,
        );
        let patterns = input(
            "*.tmp, .git, cache",
            pair.as_ref()
                .map_or_else(String::new, |p| p.exclude.join(", ")),
            cx,
        );
        let restore = window.focused(cx).unwrap_or_else(|| self.focus_handle(cx));
        let focus = cx.focus_handle();
        name.update(cx, |input, cx| input.select_all_text(cx));
        window.focus(&name.read(cx).focus_handle(cx), cx);
        self.pair_editor = Some(Editor {
            focus,
            restore,
            paths: [left, right],
            name,
            patterns,
            saved: pair.is_some(),
            error: None,
        });
        cx.notify();
    }

    fn close_pair(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(d) = self.pair_editor.take() {
            window.focus(&d.restore, cx);
            cx.notify();
        }
    }
    fn save_pair(&mut self, remove: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(d) = self.pair_editor.as_mut() else {
            return;
        };
        let name = d.name.read(cx).committed_text().trim().to_owned();
        let [a, b] = &d.paths;
        let store = SettingsStore::global(cx);
        let mut pairs = store.read(cx).settings.folder_pairs.clone();
        pairs.retain(|p| !p.matches(a, b));
        if !remove {
            let rules = parse_rules(&d.patterns.read(cx).committed_text());
            let error = if a == b || !a.is_absolute() || !b.is_absolute() {
                Some("Choose two different mounted folders.".to_owned())
            } else if name.is_empty()
                || name.chars().count() > 80
                || pairs.iter().any(|p| p.name.eq_ignore_ascii_case(&name))
            {
                Some("Choose a unique name of 1 to 80 characters.".to_owned())
            } else {
                rules.as_ref().err().cloned()
            };
            if error.is_some() {
                d.error = error;
                cx.notify();
                return;
            }
            pairs.push(FolderPair {
                name,
                paths: d.paths.clone(),
                exclude: rules.unwrap(),
            });
        }
        store.update(cx, |s, cx| {
            s.update(|settings| settings.folder_pairs = pairs, cx)
        });
        self.close_pair(window, cx);
    }

    pub(super) fn render_pair_editor(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let d = self.pair_editor.as_ref()?;
        let mut dialog = Dialog::new("pair-editor", "Folder pair")
            .width(DialogWidth::Form)
            .key_context(CONTEXT)
            .focus_scope(&d.focus)
            .on_action(cx.listener(|this, _: &CancelPair, w, cx| this.close_pair(w, cx)))
            .on_dismiss(
                cx.listener(|this, _: &gpui::MouseDownEvent, w, cx| this.close_pair(w, cx)),
            );
        for path in &d.paths {
            dialog = dialog.child(
                div()
                    .text_size(theme::fs_12())
                    .text_color(theme::text_muted())
                    .child(path.display().to_string()),
            );
        }
        dialog=dialog.child("Name").child(field(&d.name,window,cx))
            .child("Exclude from sync in both directions").child(field(&d.patterns,window,cx))
            .child(div().text_size(theme::fs_12()).text_color(theme::text_muted()).child("Separate names with commas. * matches any text and ? matches one character. Matches ignore case at every depth."));
        if let Some(error) = &d.error {
            dialog = dialog.child(error_line(error.clone()));
        }
        if d.saved {
            dialog =
                dialog.child(Button::new("forget-pair", "Forget pair").on_click(
                    cx.listener(|this, _: &ClickEvent, w, cx| this.save_pair(true, w, cx)),
                ));
        }
        Some(
            dialog
                .buttons(DialogButtons::new(
                    Button::new("pair-cancel", "Cancel").on_click(
                        cx.listener(|this, _: &ClickEvent, w, cx| this.close_pair(w, cx)),
                    ),
                    Button::new("pair-save", "Save pair").on_click(
                        cx.listener(|this, _: &ClickEvent, w, cx| this.save_pair(false, w, cx)),
                    ),
                ))
                .into_any_element(),
        )
    }
}

#[cfg(test)]
#[test]
fn folder_pairs_persist_and_match_in_both_directions() {
    use crate::settings::Settings;
    let mut settings = Settings::default();
    let paths = [PathBuf::from("/one"), PathBuf::from("/two")];
    let rules = parse_rules(" *.TMP, cache, ,*.tmp ").unwrap();
    assert_eq!(rules, ["*.TMP", "cache"]);
    assert!(parse_rules("cache/sub").is_err());
    settings.folder_pairs.push(FolderPair {
        name: "Work".into(),
        paths: paths.clone(),
        exclude: rules,
    });
    let restored: Settings =
        serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
    assert_eq!(restored.folder_pairs, settings.folder_pairs);
    assert!(restored.folder_pairs[0].matches(&paths[1], &paths[0]));
}
