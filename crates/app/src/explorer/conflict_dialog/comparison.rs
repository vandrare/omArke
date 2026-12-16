//! Compare just the selected pair. Thumbnail work shares the normal media budget.
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use arke_core::{
    Entry, EntryKind,
    filetype::{FileKind, file_kind},
};
use gpui::{AnyElement, Context, ObjectFit, div, img, prelude::*};
use rust_i18n::t;

use super::{Conflict, Dialog, Explorer, Side, details};
use crate::{media::MediaKey, theme};

type Pair<T> = [Option<T>; 2];

#[derive(Default)]
pub(super) struct Snippets {
    busy: Cell<bool>,
    paths: RefCell<Pair<PathBuf>>,
    lines: RefCell<Pair<String>>,
}

fn excerpt(text: &str) -> String {
    text.lines()
        .take(4)
        .map(|line| line.chars().take(100).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
        .replace('\t', "  ")
}

impl Snippets {
    fn request(
        self: &Rc<Self>,
        paths: Pair<PathBuf>,
        explorer: &Explorer,
        cx: &mut Context<Explorer>,
    ) {
        if *self.paths.borrow() == paths || self.busy.get() {
            return;
        }
        self.paths.replace(paths.clone());
        self.lines.take();
        if paths.iter().all(Option::is_none) {
            return;
        }
        self.busy.set(true);
        let fs = Arc::clone(&explorer.services.fs);
        let shell = Arc::clone(&explorer.services.shell);
        let (tx, rx) = flume::bounded(1);
        crate::explorer::spawn_thread("conflict-text", move || {
            let lines = paths.map(|path| {
                let path = path?;
                if !std::fs::symlink_metadata(&path).ok()?.is_file() {
                    return None;
                }
                let bytes = fs.read_head(&path, 4096).ok()?;
                let (text, _) = arke_core::text::decode_text(&bytes, &|b| shell.decode_ansi(b))?;
                let snippet = excerpt(&text);
                (!snippet.trim().is_empty()).then_some(snippet)
            });
            let _ = tx.send(lines);
        });
        let previews = Rc::downgrade(self);
        cx.spawn(async move |this, cx| {
            let lines = rx.recv_async().await.unwrap_or_default();
            if let Some(state) = previews.upgrade() {
                state.lines.replace(lines);
                state.busy.set(false);
                let _ = this.update(cx, |_, cx| cx.notify());
            }
        })
        .detach();
    }
}

fn entry(path: &Path, side: Side) -> Option<Entry> {
    let kind = side.kind?;
    if kind != EntryKind::File {
        return None;
    }
    let item = Entry::new(
        path.file_name()?.to_str()?,
        kind,
        side.size,
        side.modified,
        side.attributes,
    );
    (!item.is_cloud_placeholder()).then_some(item)
}

pub(super) fn panel(
    explorer: &Explorer,
    open: &Dialog,
    conflict: &Conflict,
    cx: &mut Context<Explorer>,
) -> AnyElement {
    let pair = [
        (&conflict.source, conflict.incoming),
        (&conflict.compared, conflict.existing),
    ];
    let mut texts = Pair::default();
    let mut keys = Pair::default();
    for (ix, (path, side)) in pair.iter().copied().enumerate() {
        if !explorer.display.show_thumbnails
            || !path.parent().is_some_and(|dir| explorer.media_ok(dir, cx))
        {
            continue;
        }
        let Some(item) = entry(path, side) else {
            continue;
        };
        match file_kind(&item) {
            FileKind::Text | FileKind::Code => texts[ix] = Some(path.clone()),
            _ => keys[ix] = MediaKey::at(path.clone(), &item, Some(256)),
        }
    }
    open.previews.request(texts.clone(), explorer, cx);
    let view = cx.entity_id();
    if keys.iter().any(Option::is_some) {
        explorer.media.update(cx, |m, cx| {
            m.want_side(view, keys.iter().flatten().cloned().collect(), cx)
        });
    }
    let time = |at| explorer.services.shell.format_time(at);
    let mut cards = div()
        .id("conflict-comparison")
        .flex()
        .w_full()
        .gap(theme::s_8())
        .flex_none();
    for (ix, (path, side)) in pair.into_iter().enumerate() {
        let incoming = ix == 0;
        let info = details(&side, &time);
        let label = if incoming {
            t!("conflict.incoming", details = info)
        } else {
            t!("conflict.existing", details = info)
        };
        let snippet = (texts[ix].is_some() && texts[ix] == open.previews.paths.borrow()[ix])
            .then(|| open.previews.lines.borrow()[ix].clone())
            .flatten();
        let content = if let Some(text) = snippet {
            div()
                .debug_selector(move || format!("conflict-excerpt-{ix}"))
                .w_full()
                .overflow_hidden()
                .line_clamp(4)
                .child(text)
                .into_any_element()
        } else if let Some(image) = keys[ix]
            .as_ref()
            .and_then(|key| explorer.media.read(cx).get_or_nearby(key))
        {
            img(image)
                .debug_selector(move || format!("conflict-image-{ix}"))
                .size_full()
                .object_fit(ObjectFit::Contain)
                .into_any_element()
        } else if side.is_dir {
            super::super::kind_icon(FileKind::Folder, theme::s_32())
        } else {
            super::super::path_icon(path, theme::s_32())
        };
        cards = cards.child(
            div()
                .debug_selector(move || format!("conflict-preview-{ix}"))
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .flex()
                .flex_col()
                .gap(theme::s_4())
                .p(theme::s_8())
                .rounded(theme::r_row())
                .border_1()
                .border_color(theme::line())
                .bg(theme::wash())
                .text_size(theme::fs_12())
                .child(div().truncate().child(label.into_owned()))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .w_full()
                        .h(theme::scaled_px(76.))
                        .overflow_hidden()
                        .child(content),
                )
                .child(
                    div()
                        .text_color(theme::text_muted())
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis_start()
                        .child(path.display().to_string()),
                ),
        );
    }
    cards.into_any_element()
}

#[cfg(test)]
mod tests {
    #[test]
    fn excerpts_bound_long_lines_and_keep_unicode() {
        assert_eq!(
            super::excerpt("one\r\ntwo\n三\nfour\nfive"),
            "one\ntwo\n三\nfour"
        );
        assert_eq!(super::excerpt(&"é".repeat(200)).chars().count(), 100);
    }
}
