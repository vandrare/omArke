"""Version a functional omArke commit using the index and commit subject."""
import datetime
import os
import re
import subprocess
import sys
import tomllib
from pathlib import Path

MANIFEST = "Cargo.toml"
LOCK = "Cargo.lock"
ARCH = "packaging/linux/PKGBUILD"
LOG = "CHANGELOG.md"
FILES = (MANIFEST, LOCK, ARCH, LOG)


def git(*args):
    return subprocess.check_output(["git", *args]).decode()


def version(text):
    return tomllib.loads(text)["workspace"]["package"]["version"]


def functional(path):
    p = Path(path)
    return (path in (MANIFEST, LOCK, ARCH) or
            (p.parts[0] in {"crates", "third_party", "packaging", "installer", "tools", ".cargo"}
             and p.suffix.lower() not in {".md", ".rst"}
             and "tests" not in p.parts and p.name != "tests.rs"
             and not p.name.startswith("test_")))


def bump(files, new, entries):
    old = version(files[MANIFEST])
    if not re.fullmatch(r"\d+\.\d+\.\d+", new):
        raise ValueError("Expected a stable numeric version")

    def replace_once(path, pattern, replacement):
        text, count = re.subn(pattern, replacement, files[path], count=1, flags=re.M)
        if count != 1:
            raise ValueError(f"Check version metadata in {path}")
        files[path] = text

    replace_once(MANIFEST, rf'^(version = "){re.escape(old)}"$', rf'\g<1>{new}"')
    if version(files[MANIFEST]) != new:
        raise ValueError("Workspace version missing")
    replace_once(ARCH, rf"^pkgver={re.escape(old)}$", f"pkgver={new}")
    replace_once(ARCH, r"^pkgrel=[1-9]\d*$", "pkgrel=1")
    # Only local workspace packages inherit this version. Dependencies can
    # share the same version number, including crates from the registry.
    parts = files[LOCK].split("[[package]]")
    for i, part in enumerate(parts[1:], 1):
        pkg = tomllib.loads(part)
        if "source" not in pkg and pkg["version"] == old:
            parts[i] = part.replace(f'version = "{old}"', f'version = "{new}"', 1)
    files[LOCK] = "[[package]]".join(parts)
    head, sep, tail = files[LOG].partition("\n## ")
    if not sep or not tail.startswith(old + " ("):
        raise ValueError(f"Expected {old} at the top of {LOG}")
    files[LOG] = head.rstrip() + "\n\n" + entries.rstrip() + "\n\n## " + tail


def validate(files):
    current = version(files[MANIFEST])
    pkg = files[ARCH].splitlines()
    packages = tomllib.loads(files[LOCK])["package"]
    if (f"pkgver={current}" not in pkg or "pkgrel=1" not in pkg
            or not any(p["name"] == "arke-app" and p["version"] == current for p in packages)
            or not files[LOG].partition("\n## ")[2].startswith(current + " (")):
        raise ValueError("Stage matching Cargo, Arch and changelog versions together")


def commit_summary(paths):
    # Pre-commit runs before Git writes COMMIT_EDITMSG. For a local Linux
    # "git commit -m", take only the subject supplied to the parent Git.
    if summary := os.getenv("OMARKE_SUMMARY"):
        return summary.strip().splitlines()[0]
    parent = Path("/proc") / str(os.getppid())
    try:
        if (parent / "exe").resolve().name == "git":
            args = os.fsdecode((parent / "cmdline").read_bytes()).split("\0")
            for i, arg in enumerate(args):
                if arg == "--":
                    break
                if arg == "--message" or re.fullmatch(r"-[aqvs]*m", arg):
                    return args[i + 1].split("\n", 1)[0].strip()
                if arg.startswith("--message="):
                    return arg.split("=", 1)[1].split("\n", 1)[0].strip()
    except (OSError, IndexError):
        pass
    # Editor and GUI commits may have no subject yet. Describe the staged areas.
    names = sorted({Path(p).stem.replace("_", " ") for p in paths if p and functional(p)})
    return "Update " + ", ".join(names[:4]) + (" and related files" if len(names) > 4 else "")


def main():
    paths = git("diff", "--cached", "--name-only", "--no-renames", "-z").split("\0")
    if not any(functional(p) for p in paths if p):
        return
    if Path(git("rev-parse", "--git-path", "MERGE_HEAD").strip()).exists():
        return
    files = {p: git("show", ":" + p) for p in FILES}
    old = version(git("show", "HEAD:" + MANIFEST))
    if version(files[MANIFEST]) != old:
        validate(files)  # Manual release or a retry after a failed commit.
        return
    if paths == [ARCH, ""] and re.sub(r"(?m)^pkgrel=\d+$", "", files[ARCH]) == re.sub(
            r"(?m)^pkgrel=\d+$", "", git("show", "HEAD:" + ARCH)):
        return
    if any(p.startswith(".changeset/") and p.endswith(".md") and p != ".changeset/README.md"
           for p in paths):
        raise ValueError("Run cargo xtask version and stage its output for an explicit release")
    subject = commit_summary(paths)
    if not subject:
        return
    if subject.startswith(("fixup! ", "squash! ")):
        return
    summary = re.sub(r"^[a-z]+(?:\([^)]+\))?!?: ", "", subject)
    group = "Features" if re.match(r"^feat(?:\(|!?:)", subject) else "Fixes"
    base, patch = old.rsplit(".", 1)
    new = f"{base}.{int(patch) + 1}"
    date = datetime.datetime.now(datetime.timezone.utc).date()
    if Path(os.getenv("GIT_INDEX_FILE", "")).name.startswith("next-index-"):
        raise ValueError("Stage the intended files first, then commit without path arguments")
    for path in FILES:
        if Path(path).is_symlink() or Path(path).read_bytes() != files[path].encode():
            raise ValueError(f"Unstaged edits to {path} would be included. Stage or stash them first.")
    original = files.copy()
    bump(files, new, f"## {new} ({date})\n\n### {group}\n\n- {summary}")
    validate(files)
    try:
        for path in FILES:
            Path(path).write_text(files[path])
        git("add", "--", *FILES)
    except BaseException:
        for path in FILES:
            Path(path).write_text(original[path])
        raise
    print(f"omArke {old} -> {new} — {summary}")


if __name__ == "__main__":
    try:
        main()
    except (OSError, KeyError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(f"omArke versioning: {error}")
