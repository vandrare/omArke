from pathlib import Path
import unittest
from places import rows, capacity, user_dirs
from unittest.mock import patch
from types import SimpleNamespace
from tempfile import TemporaryDirectory


class Places(unittest.TestCase):
    def test_custom_icon_only_from_cache(self):
        with TemporaryDirectory() as d, patch.dict("os.environ", {"XDG_DATA_HOME": d}):
            directory = Path(d) / "omarke/icons"
            directory.mkdir(parents=True)
            name = "a" * 64 + ".png"
            (directory / name).touch()
            data = {"custom_icons": {"/home/test": {"file": name, "accent": True}}}
            item = list(rows("/home/test", data, []))[1]
            self.assertEqual(item["customIcon"], (directory / name).as_uri())
            self.assertTrue(item["accentIcon"])
            data["custom_icons"]["/home/test"]["file"] = "../other.png"
            self.assertNotIn("customIcon", list(rows("/home/test", data, []))[1])

    def test_names_are_data(self):
        path = '/example/<img src="test"> $(example)'
        items = list(rows('/home/test', {'folder_tags':[{'name':'<b>tag</b>', 'paths':[path,path,'--invalid']}]}, []))
        self.assertEqual(items[-1], {'path':path, 'name':path, 'icon':'tag'})
        self.assertEqual(items[-2]['tag'], '<b>tag</b>')
        widget = Path(__file__).with_name('BarWidget.qml').read_text()
        self.assertIn('textFormat: Text.PlainText',widget)
        self.assertIn("root.openPath(line.modelData.path)", widget)
        self.assertIn("Quickshell.execDetached([root.app, path])", widget)
        self.assertIn('tooltipText: root.statusText || words.t("tip")',widget)

    def test_mounts_and_duplicates(self):
        items = list(rows('/home/test', {'recent':['/path','/path']},
            [r'//host/share /mnt/My\040Files cifs rw', '/dev/sdb /run/media/test/USB ext4 rw']))
        self.assertEqual(sum(r.get('path')=='/path' for r in items),1)
        self.assertIn({'section':'drives'},items)
        self.assertEqual(items[-2]['name'], 'USB')
        self.assertEqual(items[-1]['icon'], 'network')
        self.assertEqual(items[-1]['name'], 'share on host')
        self.assertEqual(items[-1]['path'],'/mnt/My Files')


    def test_abbreviation_only_for_home_and_descendants(self):
        paths = ["/home/test", "/home/test/Photos", "/home/tester/Photos"]
        items = [r for r in rows("/home/test", {"recent": paths}, []) if r.get("icon") == "recent"]
        self.assertEqual([r["name"] for r in items], ["~", "~/Photos", paths[2]])
        self.assertEqual([r["path"] for r in items], paths)

    def test_drive_names_exclude_login_and_pseudo_mounts(self):
        mounts = ["//user@host/share /mnt/docs cifs rw", "/dev/test /boot vfat rw",
                  "systemd /mnt/remote autofs rw", "proc /proc proc rw"]
        found = [x["name"] for x in rows("/home/test", {}, mounts) if x.get("drive")]
        self.assertEqual(found, ["boot", "share on host"])

    @patch("places.os.statvfs")
    def test_capacity_unavailable(self, stat):
        stat.return_value = SimpleNamespace(f_blocks=4, f_frsize=1024, f_bavail=1)
        self.assertEqual(capacity("/"), {"path": "/", "free": 1024, "total": 4096})
        stat.side_effect = OSError()
        self.assertIsNone(capacity("/"))

    def test_places_honor_custom_directories(self):
        with TemporaryDirectory() as tmp:
            config = Path(tmp)
            (config / "user-dirs.dirs").write_text(
                'XDG_DOCUMENTS_DIR="$HOME/My files"\nXDG_DOWNLOAD_DIR="$HOME/"\n'
            )
            dirs = dict(user_dirs(Path("/home/test"), config))
            self.assertEqual(dirs["documents"], "/home/test/My files")
            self.assertNotIn("downloads", dirs)


class Toggle(unittest.TestCase):
    def test_only_omarke_and_never_title(self):
        from toggle import choose
        self.assertEqual(choose([{"class":"other","title":"omarke","address":"0x1"}],"0x1",1),[])
        self.assertEqual(choose([{"class":"omarke","address":"bad input"}],"",1),[])

    def test_hide_restore_focus(self):
        from toggle import choose
        w = {"class":"omarke","address":"0x123","workspace":{"id":2,"name":"2"}}
        self.assertIn('special:omarke',choose([w],"0x123",2)[0])
        self.assertIn('focus',choose([w],"0x456",2)[0])
        w["workspace"]={"id":-4,"name":"special:omarke"}
        restore = choose([w],"",5)
        self.assertIn('workspace = "5"',restore[0])
        self.assertIn("focus",restore[1])
