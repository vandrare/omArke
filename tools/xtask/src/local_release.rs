//! Offline signing for Linux releases. No network or publication steps.
use super::{check_key, current_version, root, secret_key_from, sign};
use anyhow::{Context as _, Result, ensure};
use std::{
    fs,
    io::Write as _,
    os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _, PermissionsExt as _},
    path::PathBuf,
};

fn location() -> Result<PathBuf> {
    let home = std::env::var_os("HOME").context("HOME required")?;
    let dir = PathBuf::from(home).join(".local/state/omarke-signing");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)?;
    ensure!(
        dir.is_absolute() && !dir.canonicalize()?.starts_with(root().canonicalize()?),
        "key must be outside the checkout"
    );
    ensure!(
        dir.metadata()?.permissions().mode() & 0o077 == 0,
        "signing directory must be private"
    );
    Ok(dir.join("release.key"))
}

pub(super) fn generate() -> Result<()> {
    let path = location()?;
    let pair = minisign::KeyPair::generate_unencrypted_keypair()?;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)?;
    let secret = pair.sk.to_box(Some("omArke Linux releases"))?;
    file.write_all(secret.to_string().as_bytes())?;
    file.sync_all()?;
    let public = pair.pk.to_base64();
    fs::write(path.with_extension("pub"), &public)?;
    println!("{public}");
    Ok(())
}

pub(super) fn sign_linux() -> Result<()> {
    let path = location()?;
    ensure!(
        path.symlink_metadata()?.is_file() && path.metadata()?.permissions().mode() & 0o077 == 0,
        "expected a private signing key"
    );
    let key = secret_key_from(&fs::read_to_string(path)?)?;
    check_key(&key)?;
    let (major, minor, patch) = current_version()?;
    let version = format!("{major}.{minor}.{patch}");
    let arch = std::env::consts::ARCH;
    for asset in [
        format!("omarke-{version}-linux-{arch}.tar.gz"),
        format!("omarke-{version}-notes.md"),
    ] {
        let file = root().join("dist").join(&asset);
        ensure!(
            file.symlink_metadata()?.is_file(),
            "expected a regular file"
        );
        println!("{}", sign(&file, &asset, &version, &key)?.display());
    }
    Ok(())
}
