#!/usr/bin/env python3
"""Validate a stable omArke Git tag and extract its English GitHub release notes."""
import re
import sys
import tomllib
from pathlib import Path


def release_notes(root: Path, tag: str) -> str:
    manifest = tomllib.loads((root / "Cargo.toml").read_text())
    version = manifest["workspace"]["package"]["version"]
    if not re.fullmatch(r"\d+\.\d+\.\d+", version) or tag != f"v{version}":
        raise ValueError(f"Expected stable tag v{version}, received {tag}")
    pkg = (root / "packaging/linux/PKGBUILD").read_text().splitlines()
    if f"pkgver={version}" not in pkg or not any(re.fullmatch(r"pkgrel=[1-9]\d*", line) for line in pkg):
        raise ValueError("Check pkgver and pkgrel in packaging/linux/PKGBUILD")
    lock = tomllib.loads((root / "Cargo.lock").read_text())
    if not any(p["name"] == "arke-app" and p["version"] == version for p in lock["package"]):
        raise ValueError("Cargo.lock does not match Cargo.toml")
    changelog = (root / "CHANGELOG.md").read_text()
    sections = re.split(r"^## ", changelog, flags=re.MULTILINE)
    if len(sections) < 2:
        raise ValueError("Missing changelog entry")
    heading, _, body = sections[1].partition("\n")
    if not heading.startswith(f"{version} (") or not body.strip():
        raise ValueError(f"Expected notes for {version} at the top of CHANGELOG.md")
    return body.strip()


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("Usage: python3 tools/release_notes.py vMAJOR.MINOR.PATCH")
    try:
        print(release_notes(Path(__file__).resolve().parents[1], sys.argv[1]))
    except ValueError as error:
        sys.exit(str(error))
