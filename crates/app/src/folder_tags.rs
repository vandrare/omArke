//! Folder labels live only in the user's settings. A path may belong to several tags.
use crate::{
    assets::{Icon, tinted},
    settings::SettingsStore,
    theme,
};
use gpui::{AnyElement, App, div, prelude::*};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Tag {
    pub name: String,
    pub icon: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_icon: Option<crate::custom_icons::Assignment>,
    pub color: usize,
    pub paths: BTreeSet<PathBuf>,
}
pub(crate) const SYMBOLS: [(Icon, &str); 9] = [
    (Icon::Pin, "Pin"),
    (Icon::Workspaces, "Workspaces"),
    (Icon::Image, "Image"),
    (Icon::Camera, "Camera"),
    (Icon::FolderPlus, "Folder"),
    (Icon::Lock, "Lock"),
    (Icon::Clock, "Clock"),
    (Icon::Check, "Check"),
    (Icon::Shelf, "Shelf"),
];
pub(crate) const COLORS: [(&str, u32); 9] = [
    ("Theme", 0),
    ("Gold", 0xe0af35),
    ("Blue", 0x5599ea),
    ("Green", 0x56b881),
    ("Purple", 0xb080de),
    ("Cyan", 0x35bacc),
    ("Red", 0xe36161),
    ("Orange", 0xe58a40),
    ("Gray", 0x9098a6),
];
pub(crate) fn defaults() -> Vec<Tag> {
    [
        "Favorite",
        "Work",
        "Personal",
        "Creative",
        "Project",
        "Private",
        "Pending",
        "Completed",
        "Archive",
    ]
    .into_iter()
    .enumerate()
    .map(|(icon, name)| Tag {
        name: name.into(),
        custom_icon: None,
        icon,
        color: [1, 2, 3, 4, 5, 6, 7, 3, 8][icon],
        paths: BTreeSet::new(),
    })
    .collect()
}
pub(crate) fn color(index: usize) -> gpui::Rgba {
    let c = index % COLORS.len();
    if c == 0 {
        theme::signal()
    } else {
        gpui::rgb(COLORS[c].1)
    }
}

pub(crate) fn glyph(
    icon: usize,
    custom: Option<&crate::custom_icons::Assignment>,
    index: usize,
    size: gpui::Pixels,
) -> AnyElement {
    let tint = color(index);
    if let Some(image) = custom.and_then(|a| a.image(crate::custom_icons::rgb(tint))) {
        return gpui::img(image)
            .size(size)
            .flex_none()
            .object_fit(gpui::ObjectFit::Contain)
            .into_any_element();
    }
    tinted(SYMBOLS[icon % SYMBOLS.len()].0, size, tint)
}

impl Tag {
    pub(crate) fn glyph(&self) -> AnyElement {
        glyph(
            self.icon,
            self.custom_icon.as_ref(),
            self.color,
            theme::icon(),
        )
    }
    pub(crate) fn toggle(&mut self, paths: &[PathBuf]) {
        let remove = paths.iter().all(|p| self.paths.contains(p));
        for path in paths {
            if remove {
                self.paths.remove(path);
            } else {
                self.paths.insert(path.clone());
            }
        }
    }
}
pub(crate) fn badges(path: &Path, tile: bool, cx: &App) -> Option<AnyElement> {
    let store = SettingsStore::try_global(cx)?;
    if !store.read(cx).settings.show_tag_badges {
        return None;
    }
    let mut matches = store
        .read(cx)
        .settings
        .folder_tags
        .iter()
        .filter(|t| t.paths.contains(path))
        .peekable();
    matches.peek()?;
    let mut row = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(theme::scaled_px(2.));
    if tile {
        row = row
            .absolute()
            .right_0()
            .bottom_0()
            .bg(theme::surface())
            .rounded(theme::r_4())
            .p(theme::scaled_px(2.));
    }
    let limit = if tile { 2 } else { 3 };
    for tag in matches.by_ref().take(limit) {
        row = row.child(tag.glyph());
    }
    let extra = matches.count();
    if extra > 0 {
        row = row.child(div().text_size(theme::fs_12()).child(format!("+{extra}")));
    }
    Some(row.into_any_element())
}

pub(crate) type Moves = Vec<(PathBuf, PathBuf)>;
// Apply a batch once, so swapping names does not move the first tag twice.
fn rebase(tags: &mut [Tag], moves: &Moves) {
    for tag in tags {
        tag.paths = tag
            .paths
            .iter()
            .map(|p| {
                moves
                    .iter()
                    .filter_map(|(from, to)| p.strip_prefix(from).ok().map(|rest| (from, to, rest)))
                    .max_by_key(|(from, _, _)| from.as_os_str().len())
                    .map_or_else(
                        || p.clone(),
                        |(_, to, rest)| {
                            if rest.as_os_str().is_empty() {
                                to.clone()
                            } else {
                                to.join(rest)
                            }
                        },
                    )
            })
            .collect();
    }
}
pub(crate) fn follow(moves: &Moves, cx: &mut App) {
    if moves.is_empty() {
        return;
    }
    let Some(store) = SettingsStore::try_global(cx) else {
        return;
    };
    let s = &store.read(cx).settings;
    let icons = crate::custom_icons::moved(&s.custom_icons, moves);
    let sizes = crate::custom_icons::moved(&s.grid_sizes, moves);
    if icons != s.custom_icons || sizes != s.grid_sizes {
        store.update(cx, |st, cx| {
            st.update(
                |s| {
                    s.custom_icons = icons;
                    s.grid_sizes = sizes;
                },
                cx,
            )
        });
    }
    let old = &store.read(cx).settings.folder_tags;
    if !old.iter().any(|t| !t.paths.is_empty()) {
        return;
    }
    let mut tags = old.clone();
    rebase(&mut tags, moves);
    if tags != *old {
        store.update(cx, |s, cx| s.update(|s| s.folder_tags = tags, cx));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folder_tags_legacy_and_custom_icons() {
        let mut tag = defaults().remove(0);
        let old = serde_json::to_value(&tag).unwrap();
        assert!(old.get("custom_icon").is_none());
        assert_eq!(serde_json::from_value::<Tag>(old).unwrap(), tag);
        tag.custom_icon = Some(
            serde_json::from_value(
                serde_json::json!({"file":"a".repeat(64)+".png","accent":true,"preview":false}),
            )
            .unwrap(),
        );
        let saved = serde_json::to_vec(&tag).unwrap();
        assert_eq!(serde_json::from_slice::<Tag>(&saved).unwrap(), tag);
    }

    #[test]
    fn folder_tags_settings_persist() {
        let mut settings = crate::settings::Settings::default();
        settings.show_tags_home = false;
        settings.folder_tags[0].toggle(&["/example".into()]);
        settings.folder_tags[0].name = "Custom".into();
        let restored: crate::settings::Settings =
            serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert_eq!(restored.folder_tags, settings.folder_tags);
        assert!(!restored.show_tags_home);
        assert!(restored.show_tags_sidebar && restored.show_tag_badges);
    }
    #[test]
    fn folder_tags_round_trip_and_multi_select() {
        let mut tags = defaults();
        let paths = ["/a".into(), "/b".into()];
        tags[0].toggle(&paths[..1]);
        tags[0].toggle(&paths);
        tags[1].toggle(&paths);
        assert_eq!(tags[0].paths.len(), 2);
        tags[0].toggle(&paths);
        assert!(tags[0].paths.is_empty());
        assert_eq!(tags[1].paths.len(), 2);
        let json = serde_json::to_string(&tags).unwrap();
        assert_eq!(tags, serde_json::from_str::<Vec<Tag>>(&json).unwrap());
    }
    #[test]
    fn folder_tags_follow_parent_and_swap() {
        let mut tags = defaults();
        tags[0].toggle(&["/a".into(), "/a/child".into(), "/ab".into()]);
        tags[1].toggle(&["/b".into()]);
        let moves = vec![("/a".into(), "/b".into()), ("/b".into(), "/a".into())];
        let original = tags.clone();
        rebase(&mut tags, &moves);
        assert_eq!(
            tags[0].paths,
            BTreeSet::from(["/b".into(), "/b/child".into(), "/ab".into()])
        );
        assert!(tags[1].paths.contains(Path::new("/a")));
        rebase(&mut tags, &moves);
        assert_eq!(tags, original);
    }
}
