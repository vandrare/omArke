"""Offline tests for the omArke GIO bridge."""
import runpy
import tempfile
import unittest
from pathlib import Path
from unittest.mock import Mock, patch

bridge = runpy.run_path(str(Path(__file__).with_name("omarke-shares")))
normalize = bridge["normalize"]
resolve = bridge["resolve"]


class ShareTests(unittest.TestCase):
    def test_known_servers(self):
        with patch.dict(bridge["known_servers"].__globals__,
                        volumes=lambda: {"smb://user@NAS/temp": "/mnt", "sftp://host": "/other"},
                        update_saved=lambda: {1: "smb://nas/docs", 2: "smb://backup/docs"}):
            self.assertEqual(bridge["known_servers"](), {"smb://nas/", "smb://backup/"})

    def test_discovery(self):
        def listing(server, targets):
            entries = []
            for target in targets:
                entry = Mock()
                entry.get_attribute_string.return_value = target
                entries.append(entry)
            children = Mock()
            children.__iter__ = Mock(return_value=iter(entries))
            with patch.dict(bridge["discover"].__globals__, Gio=Mock(), known_servers=set) as env:
                folder = env["Gio"].File.new_for_uri.return_value
                folder.enumerate_children.return_value = children
                return bridge["main"]("discover", server)

        self.assertEqual(listing("", ["smb://NAS", "smb://nas/", "sftp://nas",
                                     "smb://user:pass@nas/", "file:///tmp", None]), ["smb://nas/"])
        self.assertEqual(listing("smb://nas/", ["smb://nas/My Files", "smb://NAS/my%20files",
                                               "smb://nas/IPC$", "smb://elsewhere/docs",
                                               "smb://nas/docs%2Fsub", "smb://nas/%2e%2e"]),
                         ["smb://nas/My%20Files"])
        self.assertEqual(listing("", []), [])
        with self.assertRaises(ValueError):
            bridge["discover"]("smb://nas/docs")

    def test_matching(self):
        live = {"smb://nas/temp": "/mnt/files"}
        self.assertEqual(resolve(normalize("smb://NAS/Temp/My Files"), live), "/mnt/files/My Files")
        self.assertIsNone(resolve("smb://nas/temporary", live))
        self.assertIsNone(resolve("smb://other@nas/temp", live))
        self.assertIsNone(resolve("smb://nas:1234/temp", live))
        self.assertIsNone(resolve("nfs://nas/temp", live))

    def test_case_sensitive_paths(self):
        self.assertIsNone(resolve("nfs://nas/Folder", {"nfs://nas/folder": "/mnt"}))
        self.assertEqual(resolve("sftp://user@nas/Docs", {"sftp://user@nas": "/mnt"}), "/mnt/Docs")

    def test_validation(self):
        for uri in ("smb://nas", "file:///etc", "smb://me:password@nas/temp",
                    "smb://nas/temp/%2e%2e/file", "smb://nas/temp?password=test"):
            with self.assertRaises(ValueError):
                normalize(uri)
        self.assertEqual(normalize("smb://nas/My Files"), "smb://nas/My%20Files")

    def test_restore_requires_opt_in_and_respects_forget(self):
        main = bridge["main"]
        uri = "smb://nas/Temp"
        call = Mock()
        with tempfile.TemporaryDirectory() as folder:
            with patch.dict(main.__globals__, store=Path(folder) / "shares.json",
                            volumes=lambda: {}, operation=call,
                            GLib=Mock(get_user_runtime_dir=lambda: folder)):
                with self.assertRaises(ValueError):
                    main("auto", uri)
                self.assertFalse(main("bookmark", uri)[0]["auto"])
                main("restore", uri)
                call.assert_not_called()
                self.assertTrue(main("auto", uri)[0]["auto"])
                main("restore", uri)
                main("restore", uri)
                call.assert_called_once()
                self.assertTrue(call.call_args.kwargs["silent"])
                self.assertFalse(main("manual", uri)[0]["auto"])
                main("auto", uri)
                self.assertEqual(main("forget", uri), [])
                self.assertFalse(main("bookmark", uri)[0]["auto"])

    def test_mounted_share_is_not_remounted(self):
        main = bridge["main"]
        uri = "smb://nas/Temp"
        call = Mock()
        with tempfile.TemporaryDirectory() as folder:
            with patch.dict(main.__globals__, store=Path(folder) / "shares.json",
                            volumes=lambda: {"smb://nas/temp": folder}, operation=call,
                            GLib=Mock(get_user_runtime_dir=lambda: folder, format_size=str)):
                self.assertEqual(main("save", uri), folder)
                row = main("auto", uri)[0]
                self.assertEqual(row["path"], folder)
                self.assertEqual(row["server"], "nas")
                main("restore", uri)
                call.assert_not_called()

    def test_bookmarks(self):
        update = bridge["update_saved"]
        with tempfile.TemporaryDirectory() as folder:
            store = Path(folder) / "shares.json"
            with patch.dict(update.__globals__, store=store):
                update("smb://nas/Temp")
                self.assertEqual(len(update("smb://nas/temp")), 1)
                self.assertEqual(store.stat().st_mode & 0o777, 0o600)
                self.assertFalse(update("smb://nas/Temp", forget=True))


if __name__ == "__main__":
    unittest.main()
