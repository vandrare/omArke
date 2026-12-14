"""Offline tests for the omArke GIO bridge."""
import runpy
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

bridge = runpy.run_path(str(Path(__file__).with_name("omarke-shares")))
normalize = bridge["normalize"]
resolve = bridge["resolve"]


class ShareTests(unittest.TestCase):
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
