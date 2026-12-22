"""Toggle the most recently focused omArke window without quitting transfers."""
import json
import os
import re
import subprocess
from pathlib import Path


def ctl(*args):
    return subprocess.check_output(["hyprctl", *args], text=True, timeout=3)


def choose(clients, active, workspace):
    windows = [c for c in clients if c.get("class", "").lower() == "omarke"
               and re.fullmatch(r"0x[0-9a-fA-F]+", c.get("address", ""))]
    if not windows:
        return []
    window = min(windows, key=lambda c: (c["address"] != active, c.get("focusHistoryID", 9999)))
    target = 'window = "address:' + window["address"] + '"'
    if active == window["address"] and window["workspace"]["id"] > 0:
        return ['hl.dsp.window.move({ workspace = "special:omarke", follow = false, ' + target + ' })']
    actions = []
    if window["workspace"]["name"] in ("special:omarke", "special:minimized"):
        if type(workspace) is not int or workspace < 1:
            raise ValueError("No visible workspace")
        actions.append('hl.dsp.window.move({ workspace = "' + str(workspace) + '", follow = false, ' + target + ' })')
    return actions + ['hl.dsp.focus({ ' + target + ' })']


if __name__ == "__main__":
    app = Path.home()/".local/bin/omarke"
    try:
        actions = choose(json.loads(ctl("clients", "-j")),
                         json.loads(ctl("activewindow", "-j")).get("address"),
                         json.loads(ctl("activeworkspace", "-j"))["id"])
        for action in actions:
            if ctl("dispatch", action).strip() != "ok":
                raise ValueError("Dispatcher refused")
    except (ValueError, OSError, subprocess.SubprocessError, KeyError):
        actions = []
    if not actions:
        os.execl(app, str(app))
