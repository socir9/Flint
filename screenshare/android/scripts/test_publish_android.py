import importlib.util
import hashlib
import json
from pathlib import Path
import tempfile
import unittest

SPEC = importlib.util.spec_from_file_location("publisher", Path(__file__).with_name("publish-android.py"))
publisher = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(publisher)
POLICY = json.loads(Path(__file__).with_name("release-policy.json").read_text())


class PublicationTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="flint-publish-test-")
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name).resolve()
        self.feed = self.root / "feed"
        self.bundle = self.root / "bundle"
        old = self.release(self.feed / "releases" / "0.2.23", "0.2.23", 20223)
        (self.feed / publisher.MANIFEST).write_bytes(old)
        self.release(self.bundle, "0.2.24", 20224)

    def release(self, directory, version, code, payload=b"signed-apk-fixture"):
        directory.mkdir(parents=True)
        apk = f"Flint-{version}-arm64.apk"
        (directory / apk).write_bytes(payload)
        raw = json.dumps(dict(schema=1, version=version, version_code=code,
            url=POLICY["origin"] + f"android/releases/{version}/{apk}",
            bytes=len(payload), sha256=hashlib.sha256(payload).hexdigest(),
            package=POLICY["package"], abi=POLICY["abi"], min_sdk=POLICY["minSdk"],
            apk_signer_sha256=POLICY["signerSha256"])).encode()
        (directory / publisher.MANIFEST).write_bytes(raw)
        return raw

    def snapshot(self):
        return {p.relative_to(self.root): p.read_bytes() for p in self.root.rglob("*") if p.is_file()}

    def test_dry_plan_retains_rollback(self):
        before = self.snapshot()
        state = publisher.plan(self.feed, self.bundle, POLICY)
        self.assertEqual(state["old"]["version"], "0.2.23")
        self.assertFalse(state["same"])
        self.assertEqual(before, self.snapshot())

    def test_immutable_collision(self):
        self.release(self.feed / "releases" / "0.2.24", "0.2.24", 20224, b"different-apk")
        with self.assertRaises(ValueError):
            publisher.plan(self.feed, self.bundle, POLICY)

    def test_identical_retry(self):
        self.assertTrue(publisher.plan(self.feed, self.feed / "releases" / "0.2.23", POLICY)["same"])

    def test_downgrade_and_reused_code(self):
        for version, code in [("0.2.22", 20222), ("0.2.25", 20223)]:
            bundle = self.root / version
            self.release(bundle, version, code)
            with self.assertRaises(ValueError):
                publisher.plan(self.feed, bundle, POLICY)

    def test_corruption_and_signer(self):
        (self.bundle / "Flint-0.2.24-arm64.apk").write_bytes(b"corrupt")
        with self.assertRaises(ValueError):
            publisher.plan(self.feed, self.bundle, POLICY)
        state = json.loads((self.bundle / publisher.MANIFEST).read_bytes())
        state["apk_signer_sha256"] = "0" * 64
        with self.assertRaises(ValueError):
            publisher.validate(state, POLICY)

    def test_duplicate_json_fields(self):
        with self.assertRaises(ValueError):
            publisher.load(b'{"schema":1,"schema":2}')


if __name__ == "__main__":
    unittest.main()
