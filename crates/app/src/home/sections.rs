//! Home section layout, disclosure, and cached locations.
use super::*;

struct SectionPreview(SharedString);

impl Render for SectionPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(theme::s_16())
            .py(theme::s_8())
            .rounded(theme::r_8())
            .bg(theme::overlay())
            .shadow(theme::elev_float())
            .text_color(theme::text())
            .child(self.0.clone())
    }
}

fn share_label(row: &crate::assets::Share) -> String {
    let path = row
        .uri
        .split_once("://")
        .and_then(|(_, rest)| rest.split_once('/'))
        .map_or("", |(_, path)| path.trim_matches('/'));
    if path.is_empty() {
        return row.server.clone();
    }
    format!(
        "{} · {}",
        percent_encoding::percent_decode_str(path).decode_utf8_lossy(),
        row.server
    )
}

fn recent_folders(
    settings: &crate::settings::Settings,
    favorites: &[Favorite],
    places: &[Place],
) -> Vec<PathBuf> {
    if !settings.remember_folders || !settings.home_recent_folders {
        return Vec::new();
    }
    let mut result = Vec::new();
    for path in &settings.recent {
        if path.file_name().is_none()
            || favorites.iter().any(|(p, ..)| p == path)
            || places
                .iter()
                .any(|p| p.path == *path && matches!(p.kind, PlaceKind::Drive { .. }))
            || result.contains(path)
        {
            continue;
        }
        result.push(path.clone());
        if result.len() == 6 {
            break;
        }
    }
    result
}

impl HomePage {
    pub(crate) fn sync_network(
        &mut self,
        rows: &[crate::assets::Share],
        retrying: &std::collections::HashSet<String>,
    ) -> bool {
        if self.network == rows && &self.retrying == retrying {
            return false;
        }
        self.network = rows.to_vec();
        self.retrying.clone_from(retrying);
        true
    }

    fn heading(&self, block: HomeBlock, closed: bool, cx: &mut Context<Self>) -> AnyElement {
        let title: SharedString = match block {
            HomeBlock::Favorites => t!("sidebar.favorites").into_owned(),
            HomeBlock::Folders => "Recent folders".to_owned(),
            HomeBlock::Storage => t!("home.drives").into_owned(),
            HomeBlock::Files => t!("home.recent").into_owned(),
        }
        .into();
        let drag_label = title.clone();
        let key = format!("home-section-{block:?}");
        let toggle = div()
            .id(SharedString::from(key.clone()))
            .debug_selector(move || key.clone())
            .a11y_button(title.clone())
            .flex()
            .flex_1()
            .items_center()
            .gap(theme::s_8())
            .rounded(theme::r_8())
            .px(theme::s_4())
            .h(theme::h_row_side())
            .cursor_pointer()
            .hover(|s| s.bg(theme::wash()))
            .drag_over::<HomeBlock>(|s, _, _, _| s.bg(theme::selection()))
            .child(
                svg()
                    .path(Icon::ChevronRight.path())
                    .size(theme::icon_sm())
                    .text_color(theme::signal())
                    .when(!closed, |s| {
                        s.with_transformation(gpui::Transformation::rotate(gpui::percentage(0.25)))
                    }),
            )
            .child(title.clone())
            .child(
                svg()
                    .path(Icon::Grip.path())
                    .size(theme::icon_sm())
                    .text_color(theme::text_subtle()),
            )
            .tooltip(crate::workspace::tooltip(
                "Click to collapse or expand. Drag onto another heading to move.",
            ))
            .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                SettingsStore::global(cx).update(cx, |store, cx| {
                    store.update(
                        |s| {
                            if s.home_collapsed.contains(&block) {
                                s.home_collapsed.retain(|b| *b != block);
                            } else {
                                s.home_collapsed.push(block);
                            }
                        },
                        cx,
                    )
                });
                cx.notify();
            }))
            .on_drag(block, move |_, _, _, cx| {
                cx.new(|_| SectionPreview(drag_label.clone()))
            })
            .on_drop(cx.listener(move |_, from: &HomeBlock, _, cx| {
                let source = *from;
                if source != block {
                    SettingsStore::global(cx).update(cx, |store, cx| {
                        store.update(
                            |s| s.home_order = HomeBlock::move_to(&s.home_order, source, block),
                            cx,
                        )
                    });
                    cx.notify();
                }
            }));
        let more = block == HomeBlock::Files
            && !closed
            && self.recent.as_ref().is_some_and(|files| files.len() > 5)
            && cfg!(target_os = "linux");
        div()
            .id(SharedString::from(format!("home-heading-{block:?}")))
            .a11y(gpui::Role::Heading, title)
            .aria_level(2)
            .flex()
            .items_center()
            .pt(theme::s_12() + theme::paper_gap())
            .pb(theme::paper_gap())
            .text_size(theme::fs_15())
            .font_weight(theme::FW_STRONG)
            .child(toggle)
            .when(more, |d| {
                let label = if self.all_files {
                    "Show fewer"
                } else {
                    "View all"
                };
                d.child(
                    div()
                        .id("home-more-files")
                        .debug_selector(|| "home-more-files".into())
                        .a11y_button(label)
                        .px(theme::s_8())
                        .py(theme::s_4())
                        .text_color(theme::signal())
                        .text_size(theme::fs_13())
                        .cursor_pointer()
                        .child(label)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.all_files = !this.all_files;
                            cx.notify();
                        })),
                )
            })
            .into_any_element()
    }

    pub(super) fn home_sections(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let s = &SettingsStore::global(cx).read(cx).settings;
        let order = HomeBlock::ordered(&s.home_order);
        let collapsed = s.home_collapsed.clone();
        let folders = recent_folders(s, &self.favorites, &self.places);
        let favorites = s.home_favorites
            && !s.is_hidden(SidebarSection::Favorites)
            && !self.favorites.is_empty();
        let files = s.home_recent_files && self.show_recent;
        let storage = s.home_storage;
        let mut out = Vec::new();
        let grid = |items: Vec<AnyElement>| {
            div()
                .flex()
                .flex_wrap()
                .gap(theme::s_8() + theme::paper_gap())
                .children(items)
                .into_any_element()
        };
        for block in order {
            let visible = match block {
                HomeBlock::Favorites => favorites,
                HomeBlock::Folders => !folders.is_empty(),
                HomeBlock::Storage => storage,
                HomeBlock::Files => files,
            };
            if !visible {
                continue;
            }
            let closed = collapsed.contains(&block);
            out.push(self.heading(block, closed, cx));
            if closed {
                continue;
            }
            out.push(match block {
                HomeBlock::Favorites => grid(
                    self.favorites
                        .iter()
                        .enumerate()
                        .map(|(ix, (path, label, icon))| {
                            self.quick_card(ix, path, label, *icon, cx)
                        })
                        .collect(),
                ),
                HomeBlock::Folders => grid(
                    folders
                        .iter()
                        .enumerate()
                        .map(|(ix, path)| {
                            let id = ("home-folder", ix);
                            let name = path
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into_owned();
                            let event = HomeEvent::OpenFolder(path.clone());
                            let card = Self::place_card(
                                id,
                                self.card_picked(id),
                                Icon::Folder,
                                CardName::Text(name),
                                path.parent().map(|p| p.display().to_string()),
                                None,
                                event.clone(),
                                cx,
                            );
                            self.key_spot(
                                card,
                                || {
                                    KeySpot::new(
                                        Spot::Card(card_key(id)),
                                        Section::Folders,
                                        Open::Event(event),
                                        Some((MenuOf::Place, path.clone())),
                                    )
                                },
                                cx,
                            )
                            .into_any_element()
                        })
                        .collect(),
                ),
                HomeBlock::Storage => grid(self.storage_cards(cx)),
                HomeBlock::Files => self.render_recent(cx),
            });
        }
        if out.is_empty() {
            out.push(
                div()
                    .pt(theme::s_24())
                    .text_color(theme::text_muted())
                    .child("Choose Home sections in Settings → Sidebar and Home.")
                    .into_any_element(),
            );
        }
        out
    }

    fn storage_cards(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        // Network hidden in the sidebar (#584) hides the block here too, as for Favorites (#539);
        // the mapped drives then stay in reach among the drives, as the sidebar keeps them under
        // This PC (#387). Collapsed is not hidden.
        let network_hidden = SettingsStore::global(cx)
            .read(cx)
            .settings
            .is_hidden(SidebarSection::Network);
        let places = Arc::clone(&self.places);
        let mut drives: Vec<AnyElement> = places
            .iter()
            .filter_map(|p| drive_card_space(p, network_hidden).map(|space| (p, space)))
            .enumerate()
            .map(|(ix, (p, space))| {
                let id = ("home-drive", ix);
                let path = p.path.clone();
                let card = Self::place_card(
                    id,
                    self.card_picked(id),
                    if matches!(p.kind, PlaceKind::Drive { remote: true, .. }) {
                        Icon::NetDrive
                    } else {
                        Icon::Drive
                    },
                    CardName::Text(p.label.clone()),
                    None,
                    space,
                    HomeEvent::OpenFolder(p.path.clone()),
                    cx,
                );
                self.key_spot(
                    card,
                    || {
                        KeySpot::new(
                            Spot::Card(card_key(id)),
                            Section::Drives,
                            Open::Event(HomeEvent::OpenFolder(path.clone())),
                            Some((MenuOf::Place, path)),
                        )
                    },
                    cx,
                )
                .into_any_element()
            })
            .collect();
        if !SettingsStore::global(cx).read(cx).settings.recycle_pinned {
            let id = ("home-recycle", 0);
            let card = Self::place_card(
                id,
                self.card_picked(id),
                Icon::Trash,
                CardName::Text(t!("recycle.title").into_owned()),
                None,
                None,
                HomeEvent::OpenRecycle,
                cx,
            );
            let card = self.key_spot(
                card,
                || {
                    KeySpot::new(
                        Spot::Card(card_key(id)),
                        Section::Drives,
                        Open::Event(HomeEvent::OpenRecycle),
                        None,
                    )
                },
                cx,
            );
            drives.push(card.into_any_element());
        }
        // Network: mapped drives and recently opened shares
        let mut net: Vec<(String, PathBuf)> = self
            .places
            .iter()
            .filter(|p| !network_hidden && matches!(p.kind, PlaceKind::Drive { remote: true, .. }))
            .map(|p| {
                (
                    crate::place_names::place_label(&self.names, p),
                    p.path.clone(),
                )
            })
            .collect();
        if network_hidden {
            return drives;
        }
        for row in &self.network {
            if let Some(path) = &row.path
                && !net.iter().any(|(_, p)| p == path)
            {
                net.push((share_label(row), path.clone()));
            }
        }
        for share in self.shares.iter().filter(|_| !network_hidden) {
            if !net.iter().any(|(_, p)| arke_core::path::same(p, share)) {
                let label = crate::place_names::shown_name(&self.names, share)
                    .unwrap_or_else(|| share.display().to_string());
                net.push((label, share.clone()));
            }
        }
        let net: Vec<AnyElement> = net
            .into_iter()
            .enumerate()
            .map(|(ix, (label, path))| {
                let cached = self.network.iter().find(|r| r.path.as_ref() == Some(&path));
                let mount = self.places.iter().find(|p| p.path == path);
                let space = cached.and_then(|r| r.space).or_else(|| match mount?.kind {
                    PlaceKind::Drive { space, .. } => space,
                    _ => None,
                });
                let detail = if cached.is_some() || mount.is_some() {
                    "Mounted"
                } else {
                    "Recently opened"
                };
                let id = ("home-net", ix);
                let card = Self::place_card(
                    id,
                    self.card_picked(id),
                    Icon::NetDrive,
                    self.card_name(&path, label),
                    Some(detail.into()),
                    space,
                    HomeEvent::OpenFolder(path.clone()),
                    cx,
                );
                self.key_spot(
                    card,
                    || {
                        KeySpot::new(
                            Spot::Card(card_key(id)),
                            Section::Drives,
                            Open::Event(HomeEvent::OpenFolder(path.clone())),
                            Some((MenuOf::Place, path)),
                        )
                    },
                    cx,
                )
                .into_any_element()
            })
            .collect();

        drives.extend(net);
        for (ix, row) in self
            .network
            .iter()
            .enumerate()
            .filter(|(_, r)| r.saved && r.path.is_none())
        {
            let busy = self.retrying.contains(&row.uri);
            let id = ("home-saved", ix);
            let event = HomeEvent::Reconnect(row.uri.clone());
            let detail = if busy {
                "Reconnecting…"
            } else {
                "Disconnected · Reconnect"
            };
            let card = Self::place_card(
                id,
                self.card_picked(id),
                Icon::NetDrive,
                CardName::Text(share_label(row)),
                Some(detail.to_owned()),
                None,
                event.clone(),
                cx,
            );
            drives.push(
                self.key_spot(
                    card,
                    || {
                        KeySpot::new(
                            Spot::Card(card_key(id)),
                            Section::Drives,
                            Open::Event(event),
                            None,
                        )
                    },
                    cx,
                )
                .into_any_element(),
            );
        }
        drives
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn home_history_respects_privacy_and_excludes_duplicates() {
        let mut settings = crate::settings::Settings::default();
        settings.recent = ["/a", "/b", "/b", "/disk", "/", "/c"]
            .map(PathBuf::from)
            .to_vec();
        let favorites = vec![("/a".into(), "a".into(), Icon::Folder)];
        let places = [Place {
            label: "Disk".into(),
            path: "/disk".into(),
            kind: PlaceKind::Drive {
                remote: false,
                space: None,
            },
        }];
        assert_eq!(
            recent_folders(&settings, &favorites, &places),
            [PathBuf::from("/b"), PathBuf::from("/c")]
        );
        settings.remember_folders = false;
        assert!(recent_folders(&settings, &favorites, &places).is_empty());
    }
    #[test]
    fn home_order_preserves_hidden_sections_and_repairs_duplicates() {
        use HomeBlock::*;
        assert_eq!(
            HomeBlock::move_to(&[Files, Files, Storage], Files, Folders),
            [Storage, Favorites, Folders, Files]
        );
        assert_eq!(
            HomeBlock::move_to(&[], Files, Favorites),
            [Files, Favorites, Folders, Storage]
        );
    }
    #[test]
    fn home_saved_share_labels_omit_login_details() {
        let row = crate::assets::Share {
            uri: "smb://user@nas/Team%20Files".into(),
            server: "nas".into(),
            path: None,
            saved: true,
            auto: false,
            state: "Offline".into(),
            space: None,
        };
        assert_eq!(share_label(&row), "Team Files · nas");
    }
}
