#!/usr/bin/env bash
set -euo pipefail
dest=${1:?supply staging directory}
prefix=${2:?supply final prefix}
cd "$(dirname "$0")/../.."
install -d "$dest/bin" "$dest/share/applications"
for bin in omarke arke-video-host; do
    install -Dm755 "target/debug/$bin" "$dest/lib/omarke/$bin"
done
install -Dm755 packaging/linux/omarke-shares "$dest/lib/omarke/omarke-shares"
ln -sfn ../lib/omarke/omarke "$dest/bin/omarke"
install -Dm644 crates/ui/assets/cypher/omarke.svg "$dest/share/omarke/omarke.svg"
install -Dm755 packaging/linux/omarke-icon "$dest/bin/omarke-icon"
for size in 48 128 256; do
    install -Dm644 "crates/app/assets/brand/omarke-$size.png" "$dest/share/icons/hicolor/${size}x$size/apps/omarke.png"
done
entry="$dest/share/applications/omarke.desktop"
target/debug/omarke --desktop-entry | sed "s|^Exec=omarke |Exec=$prefix/bin/omarke |" > "$entry"
desktop-file-validate "$entry"
for file in LICENSE NOTICE THIRD_PARTY_LICENSES.md THIRD_PARTY_NOTICES.md; do
    install -Dm644 "$file" "$dest/share/licenses/omarke/$file"
done
