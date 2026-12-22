//! Read-only discovery. Only equal-size candidates go through SHA-256.
//! A cleanup checks the reviewed identities and digests again after queueing.
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File, Metadata},
    io::{self, Read},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
};

#[derive(Default)]
pub(super) struct Progress {
    pub cancel: AtomicBool,
    pub files: AtomicUsize,
    pub hashed: AtomicUsize,
    pub candidates: AtomicUsize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Stamp {
    bytes: u64,
    modified: std::time::SystemTime,
    #[cfg(unix)]
    identity: (u64, u64, i64, i64),
}
impl Stamp {
    fn read(m: &Metadata) -> io::Result<Self> {
        if !m.is_file() {
            return Err(io::Error::other("Not a regular file"));
        }
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        #[cfg(unix)]
        if m.nlink() > 1 {
            return Err(io::Error::other("Multiple hard links"));
        }
        Ok(Self {
            bytes: m.len(),
            modified: m.modified()?,
            #[cfg(unix)]
            identity: (m.dev(), m.ino(), m.ctime(), m.ctime_nsec()),
        })
    }
}

#[derive(Debug, Clone)]
pub(super) struct CopyFile {
    pub path: PathBuf,
    stamp: Stamp,
    pub trashable: bool,
}

fn check(cancel: &AtomicBool) -> io::Result<()> {
    if cancel.load(Ordering::Relaxed) {
        Err(io::Error::other("Cancelled"))
    } else {
        Ok(())
    }
}

impl CopyFile {
    fn unchanged(&self) -> io::Result<()> {
        if Stamp::read(&fs::symlink_metadata(&self.path)?)? != self.stamp
            || self.path.canonicalize()? != self.path
        {
            return Err(io::Error::other("File changed"));
        }
        Ok(())
    }
    fn digest(&self, buffer: &mut [u8], cancel: &AtomicBool) -> io::Result<[u8; 32]> {
        check(cancel)?;
        #[cfg(target_os = "linux")]
        let mut file = {
            use rustix::fs::{Mode, OFlags, open};
            File::from(open(
                &self.path,
                OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
                Mode::empty(),
            )?)
        };
        #[cfg(not(target_os = "linux"))]
        let mut file = File::open(&self.path)?;
        if Stamp::read(&file.metadata()?)? != self.stamp {
            return Err(io::Error::other("File changed"));
        }
        let mut digest = Sha256::new();
        let mut left = self.stamp.bytes;
        while left > 0 {
            check(cancel)?;
            let n = file.read(buffer)?;
            if n == 0 || n as u64 > left {
                return Err(io::Error::other("Size changed"));
            }
            digest.update(&buffer[..n]);
            left -= n as u64;
        }
        self.unchanged()?;
        Ok(digest.finalize().into())
    }
}

fn can_trash(path: &Path) -> bool {
    #[cfg(target_os = "linux")]
    {
        arke_platform::linux::trash::can_trash(path)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = path;
        false
    }
}

pub(super) struct Group {
    pub files: Vec<CopyFile>,
    pub bytes: u64,
    hash: [u8; 32],
}
#[derive(Default)]
pub(super) struct Results {
    pub groups: Vec<Group>,
    pub skipped: usize,
    pub unreadable: usize,
    pub extra: u64,
}
fn trash_dir(path: &Path) -> bool {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    name == ".Trash"
        || name.starts_with(".Trash-")
        || name == "Trash"
            && path.parent().is_some_and(|p| {
                p.ends_with(".local/share")
                    || std::env::var_os("XDG_DATA_HOME").is_some_and(|dir| p == Path::new(&dir))
            })
}

pub(super) fn search(roots: &[PathBuf], hidden: bool, progress: &Progress) -> io::Result<Results> {
    let mut result = Results::default();
    let mut pending = Vec::new();
    let mut seen = HashSet::new();
    let mut sizes: HashMap<u64, Vec<CopyFile>> = HashMap::new();
    #[cfg(target_os = "linux")]
    let mounts = arke_platform::linux::mounts::mounts()
        .into_iter()
        .map(|m| m.point)
        .collect::<HashSet<_>>();
    for root in roots {
        if !root.is_absolute() || !fs::symlink_metadata(root)?.is_dir() {
            return Err(io::Error::other(format!(
                "Choose a mounted folder: {}",
                root.display()
            )));
        }
        let root = root.canonicalize()?;
        if root.ancestors().any(trash_dir) {
            return Err(io::Error::other("Choose a folder outside Trash."));
        }
        pending.push(root);
    }
    while let Some(dir) = pending.pop() {
        check(&progress.cancel)?;
        if !seen.insert(dir.clone()) {
            continue;
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            result.unreadable += 1;
            continue;
        };
        for entry in entries {
            check(&progress.cancel)?;
            let Ok(entry) = entry else {
                result.unreadable += 1;
                continue;
            };
            let path = entry.path();
            if (!hidden && entry.file_name().as_encoded_bytes().starts_with(b"."))
                || trash_dir(&path)
            {
                result.skipped += 1;
                continue;
            }
            #[cfg(target_os = "linux")]
            if mounts.contains(&path) {
                result.skipped += 1;
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                result.unreadable += 1;
                continue;
            };
            if meta.is_dir() {
                pending.push(path);
                continue;
            }
            if meta.len() == 0 || !meta.is_file() {
                result.skipped += 1;
                continue;
            }
            let Ok(stamp) = Stamp::read(&meta) else {
                result.skipped += 1;
                continue;
            };
            progress.files.fetch_add(1, Ordering::Relaxed);
            sizes.entry(stamp.bytes).or_default().push(CopyFile {
                path,
                stamp,
                trashable: false,
            });
        }
    }
    sizes.retain(|_, v| v.len() > 1);
    progress
        .candidates
        .store(sizes.values().map(Vec::len).sum(), Ordering::Relaxed);
    let mut buffer = vec![0; 256 * 1024];
    for (bytes, files) in sizes {
        let mut hashes: HashMap<[u8; 32], Vec<CopyFile>> = HashMap::new();
        for file in files {
            check(&progress.cancel)?;
            match file.digest(&mut buffer, &progress.cancel) {
                Ok(hash) => hashes.entry(hash).or_default().push(file),
                Err(_) => result.unreadable += 1,
            }
            progress.hashed.fetch_add(1, Ordering::Relaxed);
        }
        for (hash, mut files) in hashes {
            if files.len() < 2 {
                continue;
            }
            for f in &mut files {
                check(&progress.cancel)?;
                f.trashable = can_trash(&f.path);
            }
            files.sort_by(|a, b| a.path.cmp(&b.path));
            let excess = bytes.saturating_mul((files.len() - 1) as u64);
            result.extra = result.extra.saturating_add(excess);
            result.groups.push(Group { files, hash, bytes });
        }
    }
    result.groups.sort_by(|a, b| {
        b.bytes
            .cmp(&a.bytes)
            .then_with(|| a.files[0].path.cmp(&b.files[0].path))
    });
    check(&progress.cancel)?;
    Ok(result)
}

#[derive(Clone)]
pub(crate) struct Cleanup(Vec<Approved>);
#[derive(Clone)]
struct Approved {
    keeper: CopyFile,
    copies: Vec<CopyFile>,
    hash: [u8; 32],
}
impl Results {
    pub(super) fn approve(&self, chosen: &HashSet<(usize, usize)>) -> Option<Cleanup> {
        let mut approved = Vec::new();
        for (g, group) in self.groups.iter().enumerate() {
            let mut keeper = None;
            let mut copies = Vec::new();
            for (i, file) in group.files.iter().enumerate() {
                if chosen.contains(&(g, i)) {
                    if !file.trashable {
                        return None;
                    }
                    copies.push(file.clone());
                } else if keeper.is_none() {
                    keeper = Some(file.clone());
                }
            }
            if !copies.is_empty() {
                approved.push(Approved {
                    keeper: keeper?,
                    copies,
                    hash: group.hash,
                });
            }
        }
        (!approved.is_empty()).then_some(Cleanup(approved))
    }
}
impl Cleanup {
    pub(crate) fn paths(&self) -> Vec<PathBuf> {
        self.0
            .iter()
            .flat_map(|g| g.copies.iter().map(|f| f.path.clone()))
            .collect()
    }
    pub(crate) fn validate(&self, cancel: &AtomicBool) -> io::Result<()> {
        let mut buffer = vec![0; 256 * 1024];
        for group in &self.0 {
            for file in std::iter::once(&group.keeper).chain(&group.copies) {
                check(cancel)?;
                if file.digest(&mut buffer, cancel).ok() != Some(group.hash) {
                    return Err(io::Error::other(format!(
                        "Cannot verify {}. Scan again.",
                        file.path.display()
                    )));
                }
            }
        }
        for group in &self.0 {
            for file in std::iter::once(&group.keeper).chain(&group.copies) {
                check(cancel)?;
                file.unchanged()?;
            }
            for file in &group.copies {
                if !can_trash(&file.path) {
                    return Err(io::Error::other(format!(
                        "Trash unavailable for {}",
                        file.path.display()
                    )));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn verifies_content_and_deduplicates_overlapping_roots() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let sub = root.join("nested");
        fs::create_dir(&sub).unwrap();
        fs::write(root.join("one"), b"same").unwrap();
        fs::write(sub.join("two"), b"same").unwrap();
        fs::write(root.join("other"), b"diff").unwrap();
        fs::write(root.join(".hidden"), b"same").unwrap();
        fs::write(root.join("unique"), b"different length").unwrap();
        fs::write(root.join("zero"), b"").unwrap();
        fs::write(root.join("empty"), b"").unwrap();
        let roots = [root.to_owned(), sub];
        let progress = Progress::default();
        let result = search(&roots, false, &progress).unwrap();
        assert_eq!(result.groups.len(), 1);
        assert_eq!(result.groups[0].files.len(), 2);
        assert_eq!(result.extra, 4);
        assert_eq!(progress.hashed.load(Ordering::Relaxed), 3);
        let hidden = search(&roots, true, &Progress::default()).unwrap();
        assert_eq!(hidden.groups[0].files.len(), 3);
        assert_eq!(hidden.extra, 8);
    }

    #[cfg(unix)]
    #[test]
    fn ignores_links_cycles_and_special_files() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        fs::write(dir.join("one"), b"x").unwrap();
        fs::hard_link(dir.join("one"), dir.join("alias")).unwrap();
        fs::write(dir.join("regular"), b"x").unwrap();
        std::os::unix::fs::symlink(dir, dir.join("cycle")).unwrap();
        std::os::unix::fs::symlink(dir.join("regular"), dir.join("link")).unwrap();
        let result = search(&[dir.to_owned()], true, &Progress::default()).unwrap();
        assert!(result.groups.is_empty());
        assert_eq!(result.skipped, 4);
    }

    #[test]
    fn requires_a_keeper_and_refuses_stale_cleanup() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        for name in ["a", "b"] {
            fs::write(root.join(name), b"123").unwrap();
        }
        let mut results = search(&[root.into()], false, &Progress::default()).unwrap();
        let chosen = HashSet::from([(0, 1)]);
        results.groups[0].files[1].trashable = false;
        assert!(results.approve(&chosen).is_none());
        for file in &mut results.groups[0].files {
            file.trashable = true;
        }
        assert!(results.approve(&HashSet::new()).is_none());
        assert!(results.approve(&HashSet::from([(0, 0), (0, 1)])).is_none());
        let plan = results.approve(&chosen).unwrap();
        assert_eq!(plan.paths(), [root.join("b")]);
        assert!(plan.validate(&AtomicBool::new(true)).is_err());
        fs::write(root.join("a"), b"321").unwrap();
        assert!(plan.validate(&AtomicBool::new(false)).is_err());
        assert_eq!(fs::read(root.join("b")).unwrap(), b"123");
        fs::remove_file(root.join("a")).unwrap();
        assert!(plan.validate(&AtomicBool::new(false)).is_err());
    }

    #[test]
    fn cancelled_scan_stops() {
        let tmp = tempfile::tempdir().unwrap();
        let state = Progress::default();
        state.cancel.store(true, Ordering::Relaxed);
        assert!(search(&[tmp.path().into()], false, &state).is_err());
    }
}
