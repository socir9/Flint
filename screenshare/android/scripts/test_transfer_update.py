import hashlib
import io
import json
from pathlib import Path
import runpy
import tempfile
import unittest
from unittest.mock import patch, Mock

transfer = runpy.run_path(str(Path(__file__).with_name("transfer-update.py")))
policy = transfer["policy"]


class TransferTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name).resolve()
        self.apk = b"fixture"
        self.meta = dict(schema=1, version="1.2.3", version_code=123, package=policy["package"],
                         abi=policy["abi"], min_sdk=policy["minSdk"], apk_signer_sha256=policy["signerSha256"],
                         bytes=len(self.apk), sha256=hashlib.sha256(self.apk).hexdigest(),
                         url=policy["origin"] + "android/releases/1.2.3/Flint-1.2.3-arm64.apk")

    def wire(self, payload):
        raw = json.dumps(self.meta).encode()
        return io.BytesIO(len(raw).to_bytes(4, "big") + ("a" * 40).encode() + raw + payload)

    def test_roundtrip(self):
        raw, meta, apk, release_sha = transfer["unpack"](self.wire(self.apk), self.folder)
        self.assertEqual(meta, self.meta)
        self.assertEqual(apk.read_bytes(), self.apk)
        self.assertEqual(release_sha, "a" * 40)
        self.assertEqual(transfer["inspect_bundle"](self.folder), (raw, meta, apk))

    def test_wrong_signer(self):
        self.meta["apk_signer_sha256"] = "0" * 64
        with self.assertRaises(ValueError):
            transfer["unpack"](self.wire(self.apk), self.folder)

    def test_invalid_framing_and_corruption(self):
        for stream in (io.BytesIO(b""), io.BytesIO(b"xxxx"), self.wire(b"tiny"),
                       self.wire(b"fixturE"), self.wire(self.apk + b"!")):
            with tempfile.TemporaryDirectory() as tmp, self.assertRaises(ValueError):
                transfer["unpack"](stream, Path(tmp).resolve())

    def test_readback(self):
        raw = json.dumps(self.meta).encode()
        with patch("urllib.request.build_opener") as factory:
            opener = Mock()
            factory.return_value = opener
            opener.open.side_effect = [io.BytesIO(data) for data in (raw, raw, self.apk, raw, raw, b"wrong")]
            transfer["readback"](raw, self.meta)
            with self.assertRaises(ValueError):
                transfer["readback"](raw, self.meta)
