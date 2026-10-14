import importlib.util
import ctypes
import hashlib
import json
import os
from pathlib import Path
import stat
import sys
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

    @unittest.skipUnless(sys.platform == 'linux' and hasattr(os, 'geteuid') and os.geteuid() == 0
                         and hasattr(ctypes.CDLL(None), 'renameat2')
                         and os.environ.get('FLINT_PUBLISH_FIXTURE') == '1',
                         'Requires explicitly isolated root container with /var/www tmpfs')
    def test_atomic_activation_retry_cas_and_rollback(self):
        # Fail before touching an existing web root, even if run by mistake.
        web = Path('/var/www/html')
        self.assertFalse(web.exists(), 'Only an empty isolated container is permitted')
        web.mkdir(parents=True, mode=0o755)
        os.chown(web, 1000, 1001)
        self.feed = web / 'orbitchat-native' / 'android'
        old = self.release(self.feed / 'releases' / '0.2.23', '0.2.23', 20223)
        (self.feed / publisher.MANIFEST).write_bytes(old)
        (self.feed.parent / 'metadata-history').mkdir()
        native = self.feed.parent / 'native-update-manifest.json'
        native.write_bytes(b'desktop-feed-must-not-change')
        state = publisher.plan(self.feed, self.bundle, POLICY)
        publisher.activate(self.feed, self.bundle, POLICY, state)
        self.assertEqual(publisher.load((self.feed / publisher.MANIFEST).read_bytes())['version'], '0.2.24')
        self.assertEqual((self.feed / 'releases' / '0.2.23' / publisher.MANIFEST).read_bytes(), old)
        backups = list((self.feed.parent / 'metadata-history').glob('mobile-*.json'))
        self.assertEqual(len(backups), 1)
        self.assertEqual(backups[0].read_bytes(), old)
        retry = publisher.plan(self.feed, self.bundle, POLICY)
        self.assertTrue(retry['same'])
        publisher.activate(self.feed, self.bundle, POLICY, retry)
        with self.assertRaisesRegex(ValueError, 'Stale CAS'):
            publisher.activate(self.feed, self.bundle, POLICY, state)
        info = web.stat()
        self.assertEqual((info.st_uid, info.st_gid, stat.S_IMODE(info.st_mode)), (1000, 1001, 0o755))
        self.assertEqual(native.read_bytes(), b'desktop-feed-must-not-change')
        bundle = self.root / 'next-bundle'
        self.release(bundle, '0.2.25', 20225)
        planned = publisher.plan(self.feed, bundle, POLICY)
        with (bundle / publisher.MANIFEST).open('ab') as stream:
            stream.write(b'\n')
        with self.assertRaisesRegex(ValueError, 'Handoff/CAS changed'):
            publisher.activate(self.feed, bundle, POLICY, planned)
        os.chmod(self.feed.parent, 0o777)
        with self.assertRaisesRegex(ValueError, 'Untrusted feed'):
            publisher.activate(self.feed, self.bundle, POLICY, retry)
        self.assertEqual(web.stat().st_uid, 1000, 'Parent ownership must be restored on failure too')


if __name__ == "__main__":
    unittest.main()
