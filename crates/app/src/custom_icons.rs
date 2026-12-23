//! Content-addressed user icons. Only generated cache names are accepted from settings.
use crate::{settings::SettingsStore, theme};
use gpui::{AnyElement, App, Pixels, RenderImage, img, prelude::*};
use serde::{Deserialize, Serialize};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Assignment {
    file: String,
    accent: bool,
    preview: bool,
}

fn root() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")))
        .map(|p| p.join("omarke/icons"))
}
pub(crate) fn accent() -> [u8; 3] {
    rgb(theme::signal())
}
pub(crate) fn rgb(c: gpui::Rgba) -> [u8; 3] {
    [c.r, c.g, c.b].map(|x| (x * 255.).round() as u8)
}
type Images = BTreeMap<(String, Option<[u8; 3]>), Arc<RenderImage>>;
thread_local! {static CACHE: RefCell<Images> = const {RefCell::new(BTreeMap::new())};}

impl Assignment {
    pub(crate) fn image(&self, color: [u8; 3]) -> Option<Arc<RenderImage>> {
        let hash = self.file.strip_suffix(".png")?;
        if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let key = (self.file.clone(), self.accent.then_some(color));
        CACHE.with_borrow_mut(|cache| {
            if let Some(i) = cache.get(&key) {
                return Some(i.clone());
            }
            let path = root()?.join(&self.file);
            let mut reader = image::ImageReader::open(path).ok()?;
            let mut limits = image::Limits::default();
            limits.max_image_width = Some(512);
            limits.max_image_height = Some(512);
            reader.limits(limits);
            let mut pixels = reader.decode().ok()?.into_rgba8();
            for pixel in pixels.pixels_mut() {
                if let Some(rgb) = key.1 {
                    pixel.0[..3].copy_from_slice(&rgb);
                }
                pixel.0.swap(0, 2);
            }
            let image = Arc::new(RenderImage::new(vec![image::Frame::new(pixels)]));
            if cache.len() >= 64 {
                cache.pop_first();
            }
            cache.insert(key, image.clone());
            Some(image)
        })
    }
}
pub(crate) fn icon(path: &Path, size: Pixels, cx: &App) -> Option<AnyElement> {
    visual(path, size, None, cx)
}
pub(crate) fn visual(
    path: &Path,
    size: Pixels,
    pictures: Option<Arc<RenderImage>>,
    cx: &App,
) -> Option<AnyElement> {
    let store = SettingsStore::try_global(cx)?;
    let a = store.read(cx).settings.custom_icons.get(path)?;
    let icon = img(a.image(accent())?)
        .size(size)
        .flex_none()
        .object_fit(gpui::ObjectFit::Contain);
    if a.preview
        && let Some(pic) = pictures
    {
        return Some(
            gpui::div()
                .relative()
                .size(size)
                .child(icon)
                .child(
                    img(pic)
                        .absolute()
                        .bottom_0()
                        .right_0()
                        .size(size * 0.62)
                        .object_fit(gpui::ObjectFit::Contain),
                )
                .into_any_element(),
        );
    }
    Some(icon.into_any_element())
}

pub(crate) enum Target {
    File,
    Folder,
    Tag,
}

pub(crate) fn pick(target: Target, [r, g, b]: [u8; 3]) -> Result<Option<Assignment>, String> {
    let dir = root().ok_or("Cannot locate icon directory")?;
    // Embed the picker and Cypher art so installed and development builds behave alike.
    macro_rules! folders { ($($name:literal),*) => { [$(include_str!(concat!("../../ui/assets/cypher/folder-", $name, ".svg"))),*] }; }
    let art = folders!(
        "documents",
        "download",
        "music",
        "pictures",
        "videos",
        "remote",
        "publicshare",
        "templates"
    );
    let output = std::process::Command::new("/usr/bin/python3")
        .env("GSK_RENDERER", "cairo")
        .args(["-I", "-c", include_str!("icon_picker.py")])
        .arg(dir)
        .arg(format!("#{r:02x}{g:02x}{b:02x}"))
        .arg(match target {
            Target::Folder => "folder",
            Target::File => "file",
            Target::Tag => "tag",
        })
        .args(art)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        eprintln!("{}", String::from_utf8_lossy(&output.stderr));
        return Err("Could not open icon picker. Check GTK 4 and Python GObject.".into());
    }
    if output.stdout.is_empty() {
        return Err("Cancelled".into());
    }
    serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())
}

pub(crate) fn moved<T: Clone>(
    map: &BTreeMap<PathBuf, T>,
    moves: &crate::folder_tags::Moves,
) -> BTreeMap<PathBuf, T> {
    let mut result = map.clone();
    let mut changes = Vec::new();
    for (path, v) in map {
        if let Some((from, to)) = moves
            .iter()
            .filter(|(from, _)| path.starts_with(from))
            .max_by_key(|(from, _)| from.as_os_str().len())
        {
            let suffix = path.strip_prefix(from).unwrap();
            result.remove(path);
            changes.push((
                if suffix.as_os_str().is_empty() {
                    to.clone()
                } else {
                    to.join(suffix)
                },
                v.clone(),
            ));
        }
    }
    result.extend(changes);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moved_icons_swap_and_rebase_children() {
        let paths = BTreeMap::from([
            (PathBuf::from("/a/f"), 1),
            (PathBuf::from("/b/f"), 2),
            (PathBuf::from("/ab"), 3),
        ]);
        let next = moved(
            &paths,
            &vec![("/a".into(), "/b".into()), ("/b".into(), "/a".into())],
        );
        assert_eq!(next[Path::new("/b/f")], 1);
        assert_eq!(next[Path::new("/a/f")], 2);
        assert_eq!(next[Path::new("/ab")], 3);
    }
    #[test]
    fn custom_icon_preferences_round_trip() {
        use crate::{explorer::IconSize, settings::Settings};
        let mut s = Settings::default();
        assert!(s.global_grid_size);
        s.global_grid_size = false;
        s.grid_sizes
            .insert("/photos".into(), IconSize::from_px(32.));
        s.custom_icons.insert(
            "/photos".into(),
            Assignment {
                file: "../../outside.png".into(),
                accent: false,
                preview: true,
            },
        );
        let saved: Settings = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert!(!saved.global_grid_size);
        assert_eq!(saved.grid_sizes, s.grid_sizes);
        assert_eq!(saved.custom_icons, s.custom_icons);
        assert!(
            saved.custom_icons[Path::new("/photos")]
                .image([0; 3])
                .is_none()
        );
    }
}
