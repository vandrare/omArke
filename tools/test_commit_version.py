"""Exercise the real hook in a disposable repository, without touching the checkout."""
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

from commit_version import ARCH, FILES, LOCK, LOG, MANIFEST, version


class VersionTests(unittest.TestCase):
    def git(self, *args, ok=True):
        run = subprocess.run(["git", *args], cwd=self.root, text=True, capture_output=True)
        self.assertEqual(run.returncode == 0, ok, run.stderr + run.stdout)
        return run.stdout

    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        for name in (*FILES, ".githooks/omarke/pre-commit", "tools/commit_version.py"):
            dst = self.root / name
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(Path(__file__).resolve().parents[1] / name, dst)
        self.git("init", "-q")
        self.git("config", "user.name", "Test")
        self.git("config", "user.email", "test@example.invalid")
        self.git("config", "commit.gpgsign", "false")
        self.git("add", ".")
        self.git("commit", "--no-verify", "-qm", "Baseline")
        self.git("config", "core.hooksPath", ".githooks/omarke")
        self.old = version((self.root / MANIFEST).read_text())
        base, patch = self.old.rsplit(".", 1)
        self.next = f"{base}.{int(patch) + 1}"

    def stage(self, name, value):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(value)
        self.git("add", name)

    def test_functional(self):
        self.stage("crates/demo.rs", "fn main() {}")
        self.git("commit", "-qm", "feat: Browse servers")
        self.assertEqual(version(self.git("show", "HEAD:" + MANIFEST)), self.next)
        self.assertIn(f"pkgver={self.next}", self.git("show", "HEAD:" + ARCH))
        self.assertIn(f'version = "{self.next}"', self.git("show", "HEAD:" + LOCK))
        self.assertIn("### Features\n\n- Browse servers", self.git("show", "HEAD:" + LOG))
        self.assertEqual(self.git("status", "--porcelain"), "")
        (self.root / "crates/demo.rs").write_text("fn main() { }")
        self.git("commit", "-aqm", "Update server browsing")
        self.assertNotEqual(version(self.git("show", "HEAD:" + MANIFEST)), self.next)
        self.assertEqual(self.git("status", "--porcelain"), "")

    def test_deliberate_version(self):
        from commit_version import bump
        files = {p: (self.root / p).read_text() for p in FILES}
        major, minor, _ = self.old.split(".")
        chosen = f"{major}.{int(minor) + 1}.0"
        bump(files, chosen, f"## {chosen} (2026-12-15)\n\n### Features\n\n- New release")
        for path, content in files.items():
            self.stage(path, content)
        self.git("commit", "-qm", "Release")
        self.assertEqual(version(self.git("show", "HEAD:" + MANIFEST)), chosen)

    def test_nonfunctional(self):
        self.stage("README.md", "Documentation")
        self.git("commit", "-qm", "Explain settings")
        self.stage(ARCH, (self.root / ARCH).read_text().replace("pkgrel=1", "pkgrel=2"))
        self.git("commit", "-qm", "Repackage")
        self.assertEqual(version(self.git("show", "HEAD:" + MANIFEST)), self.old)
        self.assertEqual(self.git("diff", "HEAD~2", "HEAD", "--", LOG), "")

    def test_unstaged_edits(self):
        self.stage("crates/demo.rs", "fn main() {}")
        (self.root / LOG).write_text("unfinished")
        self.git("commit", "-qm", "New feature", ok=False)
        self.assertEqual((self.root / LOG).read_text(), "unfinished")
        self.assertEqual(self.git("diff", "--cached", "--name-only"), "crates/demo.rs\n")


if __name__ == "__main__":
    unittest.main()
