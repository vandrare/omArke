//! Install only the user-owned Linux bundle. A single directory exchange keeps
//! the application and both helpers together, including during rollback.
use rustix::fs::{CWD, RenameFlags, renameat_with};
use std::{
    fs, io,
    os::unix::fs::OpenOptionsExt as _,
    path::Path,
    process::{Command, ExitCode},
};

const FILES: [&str; 3] = ["omarke", "arke-video-host", "omarke-shares"];
const PREVIOUS: &str = "omarke.previous";
const PAUSED: &str = ".omarke-update-paused";

pub(super) fn local_install(exe: &Path) -> bool {
    std::env::var_os("HOME").is_some_and(|home| {
        let path = Path::new(&home).join(".local/lib/omarke/omarke");
        path.is_absolute() && exe == path
    })
}

pub(crate) fn automatic_allowed() -> bool {
    std::env::current_exe()
        .is_ok_and(|exe| local_install(&exe) && !exe.with_file_name(PAUSED).exists())
}

fn validate(dir: &Path) -> io::Result<()> {
    if !dir.symlink_metadata()?.is_dir()
        || fs::read_dir(dir)?.count() != FILES.len() + usize::from(dir.join(PAUSED).is_file())
    {
        return Err(io::Error::other("Unexpected files in omArke installation"));
    }
    for name in FILES {
        if !dir.join(name).symlink_metadata()?.is_file() {
            return Err(io::Error::other("Expected regular omArke program files"));
        }
    }
    Ok(())
}

fn exchange(a: &Path, b: &Path) -> io::Result<()> {
    renameat_with(CWD, a, CWD, b, RenameFlags::EXCHANGE)?;
    Ok(())
}

fn lock(dir: &Path) -> io::Result<fs::File> {
    let file = fs::File::open(dir)?;
    file.try_lock()?;
    Ok(file)
}

// Operate on the exact bytes whose signature was verified. Never unpack paths,
// permissions, links or other metadata supplied by an archive.
fn stage(bytes: &[u8], dir: &Path, version: &str) -> io::Result<()> {
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(bytes));
    for entry in archive.entries()? {
        let mut entry = entry?;
        let path = entry.path()?;
        let name = FILES
            .iter()
            .find(|name| path.as_ref() == Path::new("omarke").join(name))
            .ok_or_else(|| io::Error::other("Unexpected release member"))?;
        if !entry.header().entry_type().is_file() || entry.size() > 512 * 1024 * 1024 {
            return Err(io::Error::other("Invalid release member"));
        }
        let mut output = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o755)
            .open(dir.join(name))?;
        if io::copy(&mut entry, &mut output)? != entry.size() {
            return Err(io::Error::other("Incomplete release member"));
        }
        output.sync_all()?;
    }
    validate(dir)?;
    let probe = Command::new(dir.join("omarke")).arg("--version").output()?;
    let prefix = format!("omarke {version}-");
    if !probe.status.success() || !probe.stdout.starts_with(prefix.as_bytes()) {
        return Err(io::Error::other("New omArke failed its version check"));
    }
    Ok(())
}

fn activate(dir: &Path, bytes: &[u8], version: &str) -> io::Result<()> {
    let parent = dir
        .parent()
        .ok_or_else(|| io::Error::other("Missing installation directory"))?;
    let _guard = lock(parent)?;
    validate(dir)?;
    let previous = parent.join(PREVIOUS);
    let staged = tempfile::Builder::new()
        .prefix(".omarke-install-")
        .tempdir_in(parent)?;
    stage(bytes, staged.path(), version)?;
    // Only replace a known complete backup. An unrelated directory is left alone.
    if previous.try_exists()? {
        validate(&previous)?;
        exchange(staged.path(), &previous)?;
    } else {
        renameat_with(CWD, staged.path(), CWD, &previous, RenameFlags::NOREPLACE)?;
    }
    if let Err(error) = exchange(dir, &previous) {
        if staged.path().exists() {
            exchange(&previous, staged.path())?;
        } else {
            fs::rename(&previous, staged.path())?;
        }
        return Err(error);
    }
    Ok(())
}

pub(super) fn install(exe: &Path, bytes: &[u8], version: &str) -> io::Result<()> {
    if !local_install(exe) {
        return Err(io::Error::other(
            "Self-update requires ~/.local/lib/omarke. Update other installations through their package manager or build.",
        ));
    }
    activate(exe.parent().unwrap(), bytes, version)
}

pub(super) fn rollback(exe: &Path) -> io::Result<()> {
    let dir = exe
        .parent()
        .ok_or_else(|| io::Error::other("Missing installation"))?;
    let parent = dir
        .parent()
        .ok_or_else(|| io::Error::other("Missing installation parent"))?;
    let _guard = lock(parent)?;
    let previous = parent.join(PREVIOUS);
    validate(dir)?;
    validate(&previous)?;
    // Do not immediately reinstall the release the user just backed out.
    if !previous.join(PAUSED).exists() {
        fs::File::create_new(previous.join(PAUSED))?;
    }
    exchange(dir, &previous)
}

pub(crate) fn check_command() -> ExitCode {
    match super::check(super::Channel::Stable) {
        Ok(Some(release)) => {
            println!(
                "omArke {} available\n{}\n{}",
                release.version, release.page, release.notes
            );
            ExitCode::SUCCESS
        }
        Ok(None) => {
            println!(
                "No newer stable omArke bundle for Linux {} (current {}).",
                std::env::consts::ARCH,
                crate::build_info::VERSION
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("Update check failed: {e}");
            ExitCode::FAILURE
        }
    }
}

pub(crate) fn rollback_command() -> ExitCode {
    let result = (|| {
        let exe = std::env::current_exe()?;
        if !local_install(&exe) {
            return Err(io::Error::other(
                "Rollback requires a local omArke installation",
            ));
        }
        let _listener = crate::instance::listen()
            .ok_or_else(|| io::Error::other("Quit omArke before rollback"))?;
        rollback(&exe)
    })();
    match result {
        Ok(()) => {
            println!(
                "Previous omArke restored. Automatic checks paused until the next manual update."
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("Rollback failed: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn bundle(version: &str, count: usize) -> Vec<u8> {
        let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(
            Vec::new(),
            flate2::Compression::fast(),
        ));
        for name in FILES.iter().take(count) {
            let content = format!("#!/bin/sh\necho omarke {version}-1\n");
            let mut header = tar::Header::new_gnu();
            header.set_size(content.len() as u64);
            header.set_cksum();
            tar.append_data(&mut header, format!("omarke/{name}"), content.as_bytes())
                .unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap()
    }
    #[test]
    fn complete_updates_and_rollbacks_keep_helpers_in_sync() {
        let tmp = tempfile::tempdir().unwrap();
        let live = tmp.path().join("omarke");
        fs::create_dir(&live).unwrap();
        for name in FILES {
            fs::write(live.join(name), "previous").unwrap();
        }
        assert!(activate(&live, &bundle("2.0.0", 2), "2.0.0").is_err());
        assert!(activate(&live, &bundle("1.0.0", 3), "2.0.0").is_err());
        for name in FILES {
            assert_eq!(fs::read_to_string(live.join(name)).unwrap(), "previous");
        }
        for version in ["2.0.0", "3.0.0"] {
            activate(&live, &bundle(version, 3), version).unwrap();
            for name in FILES {
                assert!(
                    fs::read_to_string(live.join(name))
                        .unwrap()
                        .contains(version)
                );
            }
        }
        rollback(&live.join("omarke")).unwrap();
        assert!(live.join(PAUSED).is_file());
        for name in FILES {
            assert!(
                fs::read_to_string(live.join(name))
                    .unwrap()
                    .contains("2.0.0")
            );
        }
    }
}

/// Run against the four local release files, without touching the installed copy.
#[cfg(test)]
#[test]
#[ignore = "requires a locally signed Linux bundle"]
fn signed_release_installs_and_rolls_back() {
    let dir = std::path::PathBuf::from(std::env::var_os("ARKE_TEST_RELEASE_DIR").unwrap());
    let version = std::env::var("ARKE_TEST_RELEASE_VERSION").unwrap();
    let name = format!("omarke-{version}{}", super::asset_suffix());
    let release = tempfile::tempdir().unwrap();
    let archive = release.path().join(&name);
    for file in [&name, &format!("{name}.minisig")] {
        fs::copy(dir.join(file), release.path().join(file)).unwrap();
    }
    let live = release.path().join("omarke");
    fs::create_dir(&live).unwrap();
    for file in FILES {
        fs::write(live.join(file), "old").unwrap();
    }
    let checked = super::check_download(&archive).unwrap();
    fs::write(&archive, "modified after verification").unwrap();
    assert!(super::check_download(&archive).is_err());
    activate(&live, &checked.bytes, &version).unwrap();
    rollback(&live.join("omarke")).unwrap();
    for file in FILES {
        assert_eq!(fs::read_to_string(live.join(file)).unwrap(), "old");
    }
}
