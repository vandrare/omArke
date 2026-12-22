"""Build the panel on demand without contacting mounted servers."""
import json
import os
from pathlib import Path
import re


def rows(home, config, mounts):
    yield {"section": "places"}
    yield {"key":"new", "path":"--new-window"}
    yield {"key":"home", "path":str(home)}
    yield {"key":"root", "path":"/"}
    yield {"key":"trash", "path":"trash:///"}
    yield {"key":"empty"}

    def group(key, paths, tag=""):
        if not isinstance(paths, list):
            return
        seen = set()
        for path in paths[:64]:
            if not isinstance(path, str) or not path.startswith("/") or len(path)>4096 or path in seen:
                continue
            if not seen:
                yield {"section":key, "tag":tag[:32]}
            seen.add(path)
            yield {"path":path,"name":path}
            if len(seen)>=10:
                break

    for key in ("favorites", "recent"):
        yield from group(key, config.get(key, []))
    tags = config.get("folder_tags", [])
    if isinstance(tags, list):
        for t in tags[:32]:
            if isinstance(t, dict) and isinstance(t.get("name"),str):
                yield from group("", t.get("paths",[]), t["name"])
    drives, network = [], []
    for line in mounts:
        parts = line.split()
        if len(parts)<3:
            continue
        path = re.sub(r'\\([0-7]{3})',lambda m:chr(int(m[1],8)),parts[1])
        if parts[2] in {"nfs","nfs4","cifs","smb3","fuse.sshfs"}:
            network.append(path)
        elif path.startswith(("/run/media/","/media/","/mnt/")):
            drives.append(path)
    yield from group("drives",drives)
    yield from group("network",network)


if __name__ == "__main__":
    home = Path.home()
    file = Path(os.getenv("XDG_CONFIG_HOME") or home/".config")/"omarke/settings.json"
    try:
        with file.open("rb") as f:
            config=json.loads(f.read(8*1024*1024))
    except (OSError,ValueError):
        config={}
    with open("/proc/self/mounts") as mounts:
        print(json.dumps(list(rows(home,config if isinstance(config,dict) else {},mounts))))
