"""Build places immediately. Capacity requests run separately from navigation."""
import json
import os
from pathlib import Path
import re
import sys

NETWORK = {"nfs", "nfs4", "cifs", "smb3", "fuse.sshfs", "sshfs", "davfs", "9p"}
DIRS = ("downloads", "documents", "pictures", "videos", "music", "desktop")


def read_config(file):
    try:
        with file.open("rb") as f:
            data = json.loads(f.read(8 * 1024 * 1024))
        return data if isinstance(data, dict) else {}
    except (OSError, ValueError):
        return {}


def user_dirs(home, config):
    # user-dirs.dirs is a shell fragment. Read literal assignments only.
    try:
        with (config / "user-dirs.dirs").open() as f:
            settings = dict(re.findall(r'^XDG_(\w+)_DIR="([^"\n]+)"', f.read(65536), re.M))
    except (OSError, UnicodeError):
        settings = {}
    for key in DIRS:
        value = settings.get("DOWNLOAD" if key == "downloads" else key.upper(), "$HOME/" + key.capitalize())
        if value.startswith("$HOME/"):
            value = str(home / value[6:])
        if value.startswith("/") and Path(value) != home:
            yield key, value


def unescape(text):
    return re.sub(r'\\([0-7]{3})', lambda m: chr(int(m[1], 8)), text)


def drives(mounts):
    disks, shares = {}, {}
    for line in mounts:
        fields = line.split()
        if len(fields) < 3:
            continue
        source, path = map(unescape, fields[:2])
        fs = fields[2]
        if not path.startswith("/") or path in ("/", "/home"):
            continue
        if fs in NETWORK:
            label = Path(path).name
            if source.startswith("//"):
                server, _, share = source[2:].partition("/")
                server = server.rsplit("@", 1)[-1]
                if server and share:
                    label = f"{share.split('/')[0]} on {server}"
            shares[path] = label
        elif fs != "autofs" and (path in ("/boot", "/var/log") or
                                 path.startswith(("/run/media/", "/media/", "/mnt/"))):
            disks[path] = Path(path).name
    for kind, items in (("drive", disks), ("network", shares)):
        for path, name in list(items.items())[:10]:
            yield {"icon": kind, "path": path, "name": name, "drive": True}


def rows(home, config, mounts, dirs=()):
    icons = config.get("custom_icons", {})
    directory = Path(os.getenv("XDG_DATA_HOME") or (Path(home) / ".local/share")) / "omarke/icons"
    for item in place_rows(home, config, mounts, dirs):
        assignment = icons.get(item.get("path")) if isinstance(icons, dict) else None
        if isinstance(assignment, dict):
            name = assignment.get("file")
            if (isinstance(name, str) and re.fullmatch(r"[a-f0-9]{64}\.png", name)
                    and directory.is_absolute() and (directory / name).is_file()):
                item["customIcon"] = (directory / name).as_uri()
                item["accentIcon"] = assignment.get("accent") is True
        yield item


def place_rows(home, config, mounts, dirs=()):
    home = str(home)
    yield {"section": "places"}
    yield {"key": "home", "path": home}
    seen = {home}
    for key, path in dirs:
        if path not in seen:
            yield {"key": key, "path": path}
            seen.add(path)

    def group(key, paths, tag=""):
        if not isinstance(paths, list):
            return
        unique = set()
        for path in paths[:64]:
            if (not isinstance(path, str) or not path.startswith("/") or
                    len(path) > 4096 or "\0" in path or path in unique):
                continue
            if not unique:
                yield {"section": key, "tag": tag[:32]}
            unique.add(path)
            display = "~" + path[len(home):] if path == home or path.startswith(home + "/") else path
            yield {"path": path, "name": display, "icon": key or "tag"}
            if len(unique) >= 10:
                break

    yield from group("recent", config.get("recent", []))
    devices = list(drives(mounts))
    if devices:
        yield {"section": "drives"}
        yield from devices
    yield from group("favorites", config.get("favorites", []))
    tags = config.get("folder_tags", [])
    if isinstance(tags, list):
        for tag in tags[:32]:
            if isinstance(tag, dict) and isinstance(tag.get("name"), str):
                yield from group("", tag.get("paths", []), tag["name"])


def capacity(path):
    try:
        stats = os.statvfs(path)
    except OSError:
        return None
    total = stats.f_blocks * stats.f_frsize
    free = stats.f_bavail * stats.f_frsize
    if total > 0 and 0 <= free <= total:
        return {"path": path, "total": total, "free": free}
    return None


if __name__ == "__main__":
    home = Path.home()
    config = Path(os.getenv("XDG_CONFIG_HOME") or home / ".config")
    with open("/proc/self/mounts", errors="replace") as mounts:
        if sys.argv[1:] == ["--capacity"]:
            for path in ["/", *(d["path"] for d in drives(mounts))]:
                info = capacity(path)
                if info:
                    print(json.dumps(info), flush=True)
        else:
            data = read_config(config / "omarke/settings.json")
            folders = ((k, p) for k, p in user_dirs(home, config) if Path(p).is_dir())
            print(json.dumps(list(rows(home, data, mounts, folders))))
