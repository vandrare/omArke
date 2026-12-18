#!/usr/bin/env bash
# Build signed release assets locally. This never uploads or publishes a release.
set -euo pipefail
cd "$(dirname "$0")/../.."
git diff --quiet HEAD -- || { echo "Commit tracked changes before signing" >&2; exit 1; }
version=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml", "rb"))["workspace"]["package"]["version"])')
arch=$(uname -m)
case "$arch" in x86_64|aarch64) ;; *) echo "Unsupported architecture" >&2; exit 1;; esac
export CARGO_PROFILE_DEV_DEBUG=0
cargo build --locked -j5 -p arke-app -p arke-video-host -p xtask --bins
built=$(target/debug/omarke --version)
[[ "$built" == "omarke $version-"*" ($(git rev-parse --short=8 HEAD))" ]] || { echo "Unexpected build $built" >&2; exit 1; }
mkdir -p dist
stage=$(mktemp -d dist/.bundle-XXXXXXXX)
trap 'rm -rf -- "$stage"' EXIT
mkdir "$stage/omarke"
install -m755 target/debug/omarke target/debug/arke-video-host packaging/linux/omarke-shares "$stage/omarke/"
python3 tools/release_notes.py "v$version" > "$stage/omarke-$version-notes.md"
archive="omarke-$version-linux-$arch.tar.gz"
tar --mtime="@$(git log -1 --format=%ct)" --owner=0 --group=0 -C "$stage" -cf - \
    omarke/omarke omarke/arke-video-host omarke/omarke-shares | gzip -n > "$stage/$archive"
mv "$stage/$archive" "$stage/omarke-$version-notes.md" dist/
target/debug/xtask linux-sign
printf 'Review dist/%s, dist/omarke-%s-notes.md and both .minisig files. Nothing uploaded.\n' "$archive" "$version"
