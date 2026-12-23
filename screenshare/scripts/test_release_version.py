import json
from pathlib import Path
import shutil
import sys
import tempfile
import tomllib
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / ".github/scripts"))
import release_version as rv


class VersionTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.src = self.root / "screenshare"
        self.manifests = [Path(folder)/"Cargo.toml" for folder in rv.PACKAGES.values()]
        for path in self.manifests + ["Cargo.lock","update-core/update-trust.json","packaging/PKGBUILD"]:
            dst = self.src/path
            dst.parent.mkdir(exist_ok=True, parents=True)
            shutil.copyfile(ROOT/"screenshare"/path, dst)

    def test_numeric_version_floor(self):
        self.assertEqual(rv.next_patch("0.2.55","0.2.56"), "0.2.57")
        self.assertEqual(rv.next_patch("0.2.9","0.2.10","0.3.2"), "0.3.3")
        for value in ("0.2.05","1.2.3-beta","0.2.65535"):
            with self.assertRaises(ValueError):
                rv.next_patch(value)

    def test_coherent_workspace(self):
        v = rv.next_patch(tomllib.loads((self.src/"Cargo.toml").read_text())["package"]["version"], "0.2.56")
        rv.apply_version(self.root, v, True)
        for path in self.manifests:
            self.assertEqual(tomllib.loads((self.src/path).read_text())["package"]["version"], v)
        packages = tomllib.loads((self.src/"Cargo.lock").read_text())["package"]
        self.assertEqual({p["name"]:p["version"] for p in packages if "source" not in p},
                         {name:v for name in rv.PACKAGES})
        self.assertIn("pkgver="+v, (self.src/"packaging/PKGBUILD").read_text().splitlines())
        self.assertEqual(json.loads((self.src/"update-core/update-trust.json").read_bytes())["source"],
                         rv.BASE+"staging/flint/")

    def test_failed_preflight_leaves_inputs_intact(self):
        path = self.src/"Cargo.toml"
        before = path.read_bytes()
        lock = self.src/"Cargo.lock"
        lock.write_text(lock.read_text().replace('name = "orbitchat-release"', 'name = "other"'))
        with self.assertRaises(ValueError):
            rv.apply_version(self.root,"1.2.3")
        self.assertEqual(path.read_bytes(), before)


if __name__ == "__main__":
    unittest.main()
