# Arch package

First [build the application](../../OMARCHY.md) from the repository root using the default target directory. This PKGBUILD packages the two locally compiled binaries, the share manager, the icon helper, desktop entry, icons and notices. It does not download prebuilt executables.

From the repository root run

```sh
cd packaging/linux
makepkg -si
```

Run makepkg as your regular user. Pacman prompts for permission to install the package. Use `makepkg -fsi` to rebuild an existing package after recompiling. Return to the repository root for the optional launcher theme hook.

## Versioning and release notes

Record each user-visible change in English. From the repository root, run the following commands when preparing an application release.

```sh
cargo xtask change patch "Describe the fix here."
cargo xtask status
cargo xtask version
```

Use `minor` for a new feature. The highest pending change determines the bump. On 0.x a breaking change also bumps the minor version. The version command consumes the pending files, updates Cargo.toml and Cargo.lock, writes the latest CHANGELOG.md entry in UTC, synchronizes pkgver and resets pkgrel to 1. For packaging-only changes, use `cargo xtask pkgrel` to increment the Arch revision independently.

Commit before compiling. About shows the package version, build channel, Git commit and UTC build date. Set SOURCE_DATE_EPOCH for reproducible dates. The CLI reports the same version and commit. The update checker compares semantic versions without the Arch suffix. A build with a separate RC or nightly version retains its channel version.

```sh
cargo build --locked -j 5 -p arke-app -p arke-video-host --bins
target/debug/omarke --version
(cd packaging/linux && makepkg)
```

For a stable release, preview the English notes with `python3 tools/release_notes.py v0.13.1`, substituting the new version. After review, tag the verified commit with the matching annotated tag, such as `v0.13.1`. Pushing that tag to GitHub triggers a workflow that validates the metadata and creates a draft release. Review the notes and attach the tested package before publishing. A packaging-only rebuild keeps the same semantic release tag.
If the tag event was missed, run `gh workflow run release.yml -f tag=v0.13.1` with the existing tag. The workflow skips existing drafts and published releases.
