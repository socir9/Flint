"""Linux-only receiver tests using an ephemeral signing key and empty temporary feeds."""
import base64
import hashlib
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import datetime as dt
import importlib.util
import sys

if sys.platform == "linux":
    from cryptography.exceptions import InvalidSignature
    from cryptography.hazmat.primitives import serialization
    from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
    spec = importlib.util.spec_from_file_location("receiver", Path(__file__).with_name("native-publish.py"))
    receiver = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(receiver)


@unittest.skipUnless(sys.platform == "linux", "The service uses Linux flock")
class PublisherTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name).resolve()
        self.key = Ed25519PrivateKey.generate()
        der = self.key.public_key().public_bytes(serialization.Encoding.DER, serialization.PublicFormat.SubjectPublicKeyInfo)
        self.enterContext(patch.multiple(receiver, ROOT=root/"www", STATE=root/"state", KEY=base64.b64encode(der)))
        for channel in ("staging", "production"):
            state = receiver.STATE/channel
            state.mkdir(parents=True, mode=0o755)
            for platform, folder, manifest, obj in (
                ("desktop", "flint", receiver.NATIVE, {"payload":{"releaseVersion":"0.2.56"}}),
                ("android", "android", receiver.MOBILE, {"version":"0.2.59","version_code":20259})):
                feed = receiver.ROOT/("staging" if channel == "staging" else "")/folder
                (feed/"releases").mkdir(parents=True, mode=0o755)
                feed.chmod(0o755)
                (feed/manifest).write_text(json.dumps(obj))
                (state/(platform+".json")).write_text('{"published":{}}')
        self.p = receiver.Publisher("staging","desktop")
        self.sha = "a"*40
        self.request = dict(operation="publish",sha=self.sha,previous=receiver.checksum(self.p.current.read_bytes()))
        self.payload = b"winlinux"
        self.sign()

    def sign(self, version="0.2.57", origin=None):
        def file(name, data):
            return dict(size=len(data), sha256=hashlib.sha256(data).hexdigest(),
                        url=(origin or self.p.base)+"releases/"+version+"/"+name)
        now = dt.datetime.now(dt.timezone.utc)
        payload = dict(schemaVersion=2, releaseVersion=version, channel="stable", minimumSupportedVersion="0.1.0",
                       publishedAt=now.isoformat(), expiresAt=(now+dt.timedelta(days=1)).isoformat(),
                       artifacts={"windows-zip":file(f"Flint-{version}-Windows-x86_64.zip", b"win"),
                                  "linux-pacman":file(f"flint-chat-{version}-1-x86_64.pkg.tar.zst", b"linux")})
        sig = self.key.sign(json.dumps(payload, sort_keys=True, separators=(",",":")).encode())
        self.raw = json.dumps(dict(payload=payload, keyId="orbitchat-private-20261006",
                                   signature=base64.b64encode(sig).decode())).encode()
        self.request["manifest"] = base64.b64encode(self.raw).decode()

    def send(self):
        return self.p.handle(self.request, io.BytesIO(self.payload))

    def test_persistent_by_sha_and_platform(self):
        self.assertFalse(self.send()["duplicate"])
        self.p = receiver.Publisher("staging","desktop")
        before = self.p.current.stat()
        self.assertTrue(self.send()["duplicate"])
        self.assertEqual(self.p.current.stat().st_ino, before.st_ino)
        for channel, platform in [("production","desktop"),("staging","android")]:
            other = receiver.Publisher(channel,platform)
            self.assertIsNone(other.handle(dict(operation="status",sha=self.sha), None)["record"])
        self.sign("0.2.58")
        with self.assertRaisesRegex(ValueError, "SHA already"):
            self.send()

    def test_invalid_signature_and_corruption(self):
        old = self.p.current.read_bytes()
        self.request["manifest"] = base64.b64encode(self.raw.replace(b"0.2.57", b"0.2.58")).decode()
        with self.assertRaises(InvalidSignature):
            self.send()
        self.sign()
        self.payload = b"winLINUX"
        with self.assertRaisesRegex(ValueError, "digest"):
            self.send()
        self.assertEqual(old, self.p.current.read_bytes())
        self.assertEqual([], list(self.p.releases.iterdir()))

    def test_reject_stale_wrong_channel_and_downgrade(self):
        self.sign(origin=receiver.BASE+"flint/")
        with self.assertRaisesRegex(ValueError, "artifact"):
            self.send()
        self.sign("0.2.56")
        with self.assertRaisesRegex(ValueError, "Downgrade"):
            self.send()
        self.sign()
        self.request["previous"] = "0"*64
        with self.assertRaisesRegex(ValueError, "Stale"):
            self.send()

    def test_interruption_after_activation(self):
        save = self.p.save
        with patch.object(self.p, "save") as mocked:
            def fault():
                if mocked.call_count == 1:
                    return save()
                raise OSError("power loss")
            mocked.side_effect = fault
            with self.assertRaises(OSError):
                self.send()
        self.assertEqual(self.p.current.read_bytes(), self.raw)
        self.p = receiver.Publisher("staging","desktop")
        self.assertTrue(self.send()["duplicate"])
        self.assertEqual(len(list(self.p.releases.iterdir())), 1)


if __name__ == "__main__":
    unittest.main()
