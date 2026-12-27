//! The sidebar's sections: each one's heading, which collapses the section and hides it,
//! the rows dropping in under a heading just expanded, and the menu of the sidebar's empty
//! space that brings hidden sections back (#323).

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, Context, Div, MouseButton, MouseDownEvent, SharedString, Stateful,
    div, prelude::*, px, svg,
};
use rust_i18n::t;

use super::{Sidebar, SidebarAction, SidebarEvent, SidebarRow, row};
use crate::a11y::A11yExt as _;
use crate::assets::Icon;
use crate::layout::Item;
use crate::layout::marks::Mark;
use crate::settings::{SettingsStore, SidebarSection};
use crate::theme;
use crate::workspace::Workspace;
use crate::workspace::arrange;
use crate::workspace::sidebar_keys::NavRow;

/// Each heading has its own clock so toggling one never finishes another's slide.
#[derive(Default)]
pub(super) struct SectionMotion {
    cue: crate::motion::Cue,
    #[cfg(test)]
    fixed: Option<f32>,
    from: f32,
    // Last expanded row range in the upper or lower scroll list.
    rows: std::cell::Cell<(bool, usize, usize)>,
    heights: Rc<std::cell::RefCell<Vec<gpui::Pixels>>>,
}

impl SectionMotion {
    fn progress(&self, sidebar: &Sidebar) -> Option<f32> {
        if !crate::motion::enabled() {
            return None;
        }
        #[cfg(test)]
        if self.fixed.is_some() {
            return self.fixed;
        }
        sidebar.cue_progress(&self.cue)
    }

    fn fraction(&self, collapsed: bool, t: f32) -> f32 {
        let target = if collapsed { 0. } else { 1. };
        self.from + (target - self.from) * crate::motion::ease_out_soft(t)
    }
}

fn slot(section: SidebarSection) -> usize {
    match section {
        SidebarSection::Favorites => 0,
        SidebarSection::ThisPc => 1,
        SidebarSection::Network => 2,
        _ => unreachable!("only collapsible headings animate"),
    }
}

impl Sidebar {
    #[cfg(test)]
    pub(crate) fn set_section_progress(&mut self, section: SidebarSection, progress: Option<f32>) {
        let motion = &mut self.section_motion[slot(section)];
        motion.fixed = progress;
        motion.cue = Default::default();
    }

    pub(super) fn section_body(
        &self,
        section: SidebarSection,
        items: &mut Vec<AnyElement>,
        start: Option<usize>,
    ) {
        let motion = &self.section_motion[slot(section)];
        if let Some(first) = start {
            motion.rows.set((self.keys.below.get(), first, items.len()));
        }
        let Some(t) = motion.progress(self) else {
            return;
        };
        let open = motion.fraction(start.is_none(), t);
        let gap = theme::s_2();
        let mut heights = motion.heights.borrow_mut();
        let Some(first) = start else {
            // Closed rows immediately leave keyboard navigation and hit testing.
            let full = heights.iter().fold(px(0.), |sum, h| sum + *h + gap);
            let remaining = full * open - gap;
            if remaining > px(0.) {
                items.push(div().flex_none().h(remaining).into_any_element());
            }
            return;
        };
        // Keep one scroll item per row and stable element IDs throughout the reveal.
        // Measure the unclipped child as tile grids and drive rows can differ in height.
        heights.resize(items.len() - first, theme::h_row_side());
        let mut remaining = heights.iter().fold(px(0.), |sum, h| sum + *h + gap) * open;
        let rows = items.split_off(first);
        for (ix, row) in rows.into_iter().enumerate() {
            let visible = remaining.clamp(px(0.), heights[ix] + gap);
            remaining -= visible;
            let measured = Rc::clone(&motion.heights);
            let inner = div().relative().flex_none().child(row).child(
                gpui::canvas(
                    move |bounds, _, _| {
                        if let Some(h) = measured.borrow_mut().get_mut(ix) {
                            *h = bounds.size.height;
                        }
                    },
                    |_, _, _, _| (),
                )
                .absolute()
                .size_full(),
            );
            items.push(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .overflow_hidden()
                    .h((visible - gap).max(px(0.)))
                    .mb(visible.min(gap) - gap)
                    .opacity(open)
                    .child(inner)
                    .into_any_element(),
            );
        }
    }

    /// A section's heading. A click collapses the section to it or expands it again
    /// (remembered), like File Explorer's groups. The chevron at its right shows on hover, and
    /// always while collapsed so the section doesn't seem to be gone. `buttons` sit before the
    /// chevron and keep their clicks to themselves. Callers add the drops the heading takes.
    pub(super) fn section_header(
        &self,
        section: SidebarSection,
        collapsed: bool,
        buttons: Vec<AnyElement>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let (id, title) = section_id(section);
        let motion = &self.section_motion[slot(section)];
        let progress = motion.progress(self);
        let open = motion.fraction(collapsed, progress.unwrap_or(1.));
        let glyph = svg()
            .path(Icon::ChevronRight.path())
            .size(theme::icon_sm())
            .text_color(theme::text_subtle())
            .with_transformation(gpui::Transformation::rotate(gpui::percentage(0.25 * open)));
        let header = div()
            .id(id)
            .debug_selector(move || id.to_owned())
            .a11y_button(title.clone())
            .a11y_open_close(!collapsed, cx.entity().downgrade(), move |this, _, cx| {
                this.toggle_section(section, cx);
            })
            .group(id)
            // Where the layout editor finds the section (`layout/marks.rs`).
            .map(|d| crate::layout::marks::mark(d, Mark::Item(Item::of_section(section))))
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .rounded(theme::r_8())
            .cursor_pointer()
            // The chevron follows the title, so the heading's buttons keep the right edge and
            // line up across sections whether or not the chevron shows.
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .child(section_label(id, section_icon(section), title))
                    .child(
                        div()
                            .h(theme::h_row_side())
                            .ml(-theme::s_4())
                            .flex()
                            .flex_none()
                            .items_center()
                            .when(!collapsed && progress.is_none(), |d| {
                                d.invisible().group_hover(id, gpui::Styled::visible)
                            })
                            .child(glyph),
                    ),
            )
            .when(!buttons.is_empty(), |d| {
                d.child(
                    div()
                        .flex()
                        .flex_none()
                        // A click on a button doesn't collapse the section too.
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .children(buttons),
                )
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.toggle_section(section, cx);
            }))
            // Hide it, move it among the sections, or bring back a hidden one (#323, #387,
            // #465), as a right click elsewhere on the sidebar does.
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |_, e: &MouseDownEvent, _, cx| {
                    // Taken here, as opening the menu took it: the press is this heading's.
                    cx.stop_propagation();
                    let items = section_menu(section, cx);
                    cx.emit(SidebarEvent::OpenMenu {
                        position: e.position,
                        items,
                    });
                }),
            );
        self.nav_row(
            header,
            SharedString::from(format!("section-{id}")),
            false,
            move || heading_row(section, collapsed),
            self.workspace.clone(),
        )
    }

    /// Collapses a section or expands it again (remembered). This PC expanded again catches up
    /// with the current folder.
    pub(super) fn toggle_section(&mut self, section: SidebarSection, cx: &mut Context<Self>) {
        let collapsed = SettingsStore::global(cx)
            .read(cx)
            .settings
            .is_collapsed(section);
        let motion = &mut self.section_motion[slot(section)];
        if crate::motion::enabled() {
            let progress = motion.cue.progress();
            motion.from = motion.fraction(collapsed, progress.unwrap_or(1.));
            if !collapsed && progress.is_none() {
                let (below, first, end) = motion.rows.get();
                let scroll = if below {
                    &self.places_below_scroll
                } else {
                    &self.places_scroll
                };
                *motion.heights.borrow_mut() = (first..end)
                    .map(|ix| {
                        scroll
                            .bounds_for_item(ix)
                            .map_or_else(theme::h_row_side, |b| b.size.height)
                    })
                    .collect();
            }
            motion.cue.fire();
        } else {
            motion.cue = Default::default();
        }
        SettingsStore::global(cx).update(cx, |s, cx| {
            s.update(|st| st.toggle_collapsed(section), cx);
        });
        cx.notify();
    }
}

/// Section heading: its icon, then its title, a row as tall as the sidebar's rows in every
/// density. `id` names the icon's debug selector (`{id}-icon`).
pub(super) fn section_label(
    id: &'static str,
    icon: Icon,
    text: impl Into<SharedString>,
) -> impl IntoElement {
    let text: SharedString = text.into();
    div()
        .flex_none()
        .h(theme::h_row_side())
        .flex()
        .items_center()
        .gap(theme::s_8())
        .px(theme::s_8())
        // Section heading (like Files): item size, semibold and full ink, so the groups read as
        // headings rather than captions; the weight alone sets them apart from the items. The
        // icon is plain and muted, so it marks the group without competing with the colored
        // place icons of the rows.
        .text_size(theme::sidebar_font())
        .font_weight(theme::FW_STRONG)
        .text_color(theme::text())
        .child(
            svg()
                .debug_selector(move || format!("{id}-icon"))
                .path(icon.path())
                .flex_none()
                .size(theme::icon())
                .text_color(theme::text_muted()),
        )
        .child(text)
}

/// The hairline that sets a section apart from what is above it. Not part of the heading, so
/// it takes no clicks and the keyboard cursor's outline stays on the heading's row.
pub(super) fn section_rule(id: &'static str) -> AnyElement {
    div()
        .debug_selector(move || format!("{id}-rule"))
        .flex_none()
        .h(theme::side_rule_h())
        .px(theme::s_8())
        .flex()
        .items_center()
        .child(div().w_full().h(px(1.)).bg(theme::line()))
        .into_any_element()
}

/// A section heading's element id (also its debug selector and hover group) and title.
pub(super) fn section_id(section: SidebarSection) -> (&'static str, SharedString) {
    let (id, title) = match section {
        // Home has its row, not a heading.
        SidebarSection::Home => ("open-home", t!("home.title")),
        // Kept from when the heading only labelled the pinned list.
        SidebarSection::Favorites => ("pin-list-label", t!("sidebar.favorites")),
        SidebarSection::ThisPc => ("this-pc-header", t!("sidebar.this_pc")),
        SidebarSection::Network => ("network-header", t!("sidebar.network")),
        // The Shelf's row, not a heading; the name is what the menu of the empty space lists.
        SidebarSection::Shelf => ("shelf-row", t!("shelf.title")),
        // The Recycle Bin's row, not a heading, as for the Shelf.
        SidebarSection::RecycleBin => ("open-recycle", t!("recycle.title")),
    };
    (id, title.into_owned().into())
}

/// The icon before a section's title: a pin for what was pinned, a drive for This PC, a globe
/// for the network.
const fn section_icon(section: SidebarSection) -> Icon {
    match section {
        SidebarSection::Home => Icon::KfHome,
        SidebarSection::Favorites => Icon::Pin,
        SidebarSection::ThisPc => Icon::Drive,
        SidebarSection::Network => Icon::Globe,
        SidebarSection::Shelf => Icon::Shelf,
        SidebarSection::RecycleBin => Icon::Trash,
    }
}

/// What a heading does for the keyboard and screen readers: Enter collapses or expands it,
/// Shift+F10 opens its menu and Shift+Alt with Up or Down moves its section (R-2).
fn heading_row(section: SidebarSection, collapsed: bool) -> NavRow {
    NavRow {
        depth: 0,
        expanded: Some(!collapsed),
        open: Rc::new(move |this, _, cx| this.toggle_section(section, cx)),
        expand: Some(Rc::new(move |this, want, cx| {
            if want == collapsed {
                this.toggle_section(section, cx);
            }
        })),
        menu: Some(Rc::new(move |_, cx| section_menu(section, cx))),
        pin: None,
        section: Some(Item::of_section(section)),
    }
}

/// The menu of a section's heading (or Home's row, or the Shelf's): Hide, Move up and Move down
/// where it can (R-2), then the menu of the sidebar's empty space, so a hidden section can be
/// brought back from any heading (#465).
pub(in crate::workspace) fn section_menu(section: SidebarSection, cx: &App) -> Vec<SidebarRow> {
    item_menu(Item::of_section(section), cx)
}

/// [`section_menu`] for any of the sidebar's sections, the tabs too.
pub(in crate::workspace) fn item_menu(item: Item, cx: &App) -> Vec<SidebarRow> {
    let shown = arrange::sidebar_shown(cx);
    let mut items = Vec::new();
    // The Favorites heading offers the compact list that was there all along but hard to find
    // (#924, #829, #522): every favorite a row, checked while they are.
    if item == Item::Favorites
        && let Some(store) = SettingsStore::try_global(cx)
    {
        let settings = &store.read(cx).settings;
        items.push(row(
            t!("sidebar.show_all_as_list"),
            SidebarAction::FavoritesAsList(settings.favorites_in_list()),
        ));
        // Desktop, Downloads and the others, taken off by mistake or long ago, come back from
        // here, where Windows has them (#1081).
        if !crate::quick_access::default_folders_missing(settings, cx).is_empty() {
            items.push(row(
                t!("sidebar.add_back_defaults"),
                SidebarAction::Layout(super::super::arrange::LayoutAction::DefaultFolders),
            ));
        }
    }
    items.extend(arrange::item_rows(item, &shown));
    items.extend(Workspace::sidebar_space_menu(cx));
    items
}

/// Whether a section of the sidebar is hidden (#323).
pub(in crate::workspace) fn section_hidden(section: SidebarSection, cx: &App) -> bool {
    SettingsStore::try_global(cx).is_some_and(|s| s.read(cx).settings.is_hidden(section))
}

impl Workspace {
    /// The menu of the sidebar's empty space (#323): "Show hidden items ›" while a section is
    /// hidden and "Reset sidebar sections" while they aren't as built (R-12), then "Expand to open
    /// folder" (#416). The Recycle Bin, a section of its own since 0.13 (#1026), comes back from
    /// "Show hidden items" like the others (#308).
    pub(super) fn sidebar_space_menu(cx: &App) -> Vec<SidebarRow> {
        let mut items = arrange::area_rows(crate::layout::Area::Sidebar, cx);
        let follow =
            SettingsStore::try_global(cx).is_some_and(|s| s.read(cx).settings.sidebar_follow);
        items.push(row(
            t!("sidebar.follow_folder"),
            SidebarAction::ToggleFollow(follow),
        ));
        items
    }

    /// Collapses a section or expands it again. This PC expanded again catches up with the
    /// current folder.
    fn toggle_section(&mut self, section: SidebarSection, cx: &mut Context<Self>) {
        self.sidebar
            .update(cx, |sidebar, cx| sidebar.toggle_section(section, cx));
        cx.notify();
    }
}
