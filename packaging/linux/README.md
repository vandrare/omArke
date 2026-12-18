# Arch package

First [build the application](../../OMARCHY.md) from the repository root using the default target directory. This PKGBUILD packages the two locally compiled binaries, the share manager, the icon helper, desktop entry, icons and notices. It does not download prebuilt executables.

From the repository root run

```sh
cd packaging/linux
makepkg -si
```

Run makepkg as your regular user. Pacman prompts for permission to install the package. Use `makepkg -fsi` to rebuild an existing package after recompiling. Return to the repository root for the optional launcher theme hook.

## Versioning and release notes

Enable automatic patch versions once per clone with Python 3.11 or later.

```sh
git config --local core.hooksPath .githooks/omarke
```

The pre-commit hook bumps the workspace patch, synchronizes Cargo.lock and pkgver, resets pkgrel to 1 and prepends an English summary to CHANGELOG.md. It stages those updates in the same commit. Use a clear English subject with `git commit -m`. On Linux the hook reads the parent Git command for that subject. For an editor or GUI, set `OMARKE_SUMMARY` to supply a summary or the hook lists the changed areas. The `feat:` prefix groups the entry under Features without changing the bump size.

Stage files before committing. Keep unstaged edits out of the four version files. If you cancel a commit, review the generated staged changes before retrying. Documentation-only commits, dedicated test files, merges and isolated pkgrel changes leave the version alone. Run `python3 -B tools/test_commit_version.py` to test the hook in temporary repositories.

For a deliberate minor release use the existing changeset workflow.

```sh
cargo xtask change minor "Describe the new functionality."
cargo xtask status
cargo xtask version
```

Stage the resulting metadata and source changes together. The hook validates an explicit version without bumping it again. On 0.x the changeset tool treats breaking changes as minor. Choose the first 1.0.0 milestone explicitly. For a packaging-only revision use `cargo xtask pkgrel` and commit just the PKGBUILD revision.

Commit before compiling. About shows the package version, build channel, Git commit and UTC build date. Set SOURCE_DATE_EPOCH for reproducible dates. The CLI reports the same version and commit. The update checker compares semantic versions without the Arch suffix. A build with a separate RC or nightly version retains its channel version.

```sh
cargo build --locked -j 5 -p arke-app -p arke-video-host --bins
target/debug/omarke --version
(cd packaging/linux && makepkg)
```

For a stable release, preview the English notes with `python3 tools/release_notes.py v0.13.6`, substituting the new version. After review, tag the verified commit with the matching annotated tag, such as `v0.13.6`. Pushing that tag to GitHub triggers a workflow that validates the metadata and creates a draft release. Review the notes and attach the tested package before publishing. A packaging-only rebuild keeps the same semantic release tag.
If the tag event was missed, run `gh workflow run release.yml -f tag=v0.13.6` with the existing tag. The workflow skips existing drafts and published releases.

## Signed Linux updates

The release workflow makes a draft. A pacman package alone does not enable in-app updates. On the signing machine, review and commit the changes, then run `packaging/linux/bundle.sh` at the intended release commit. It builds for the local architecture, checks the build identity and signs the tarball and English notes locally. It does not publish or upload anything.

The private key lives outside the checkout in `~/.local/state/omarke-signing/release.key`. Keep an encrypted offline backup. The key file itself is unencrypted and must remain owner-only. The corresponding public key is pinned in `crates/app/src/update_sig.rs`. The one-time `cargo xtask linux-keygen` command refuses to overwrite an existing key. A replacement key requires a planned rotation before switching signers.

For version X.Y.Z review these four files in `dist/` and attach them to the matching draft when authorized.

- `omarke-X.Y.Z-linux-ARCH.tar.gz`
- `omarke-X.Y.Z-linux-ARCH.tar.gz.minisig`
- `omarke-X.Y.Z-notes.md`
- `omarke-X.Y.Z-notes.md.minisig`

Use `x86_64` or `aarch64` for ARCH. Run these checks with just the target release assets in the test directory.

```sh
export ARKE_TEST_RELEASE_DIR="$PWD/dist"
export ARKE_TEST_RELEASE_VERSION=X.Y.Z
CARGO_PROFILE_DEV_DEBUG=0 cargo test --locked -p arke-app --lib -- --ignored live_release_is_signed signed_release_installs_and_rolls_back
```

The installer requires a filesystem that supports atomic directory exchange. It refuses to replace a directory containing unexpected files. The previous bundle stays in `~/.local/lib/omarke.previous`.
