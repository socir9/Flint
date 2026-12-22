import hashlib
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest


ROOT = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location('native_publish', ROOT / 'native-publish.py')
publisher = importlib.util.module_from_spec(spec)
assert spec.loader
spec.loader.exec_module(publisher)


class NativePublisherTests(unittest.TestCase):
    def test_manifest_scope_and_immutable_copy(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            package = root / 'flint-chat-1.2.3-1-x86_64.pkg.tar.zst'
            package.write_bytes(b'arch package')
            windows = root / 'Flint-windows-runtime.zip'
            windows.write_bytes(b'windows package')
            def artifact(path, name):
                return {'sha256': hashlib.sha256(path.read_bytes()).hexdigest(),
                        'size': path.stat().st_size,
                        'url': f'https://ghostdrive.zapto.org/native/flint/releases/1.2.3/{name}'}
            manifest = {'keyId': publisher.KEY_ID,
                        'payload': {'releaseVersion': '1.2.3', 'artifacts': {
                            'windows-zip': artifact(windows, windows.name),
                            'linux-pacman': artifact(package, package.name)}},
                        'signature': 'fixture'}
            (root / 'native-update-manifest.json').write_text(json.dumps(manifest), encoding='utf-8')
            loaded, version, artifacts = publisher.load_manifest(root / 'native-update-manifest.json')
            self.assertEqual(version, '1.2.3')
            self.assertEqual(set(kind for kind, _, _ in artifacts), {'windows-zip', 'linux-pacman'})
            target = root / 'published.zip'
            publisher.copy_immutable(windows, target, artifact(windows, windows.name)['sha256'], windows.stat().st_size)
            self.assertEqual(target.read_bytes(), windows.read_bytes())
            with self.assertRaises(ValueError):
                publisher.copy_immutable(package, target, artifact(package, package.name)['sha256'], package.stat().st_size)

    def test_rejects_external_artifact_url(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'manifest.json'
            manifest = {'keyId': publisher.KEY_ID, 'payload': {'releaseVersion': '1.2.3', 'artifacts': {
                'windows-zip': {'url': 'https://example.invalid/release.zip', 'sha256': 'a' * 64, 'size': 1},
                'linux-pacman': {'url': 'https://ghostdrive.zapto.org/native/flint/releases/1.2.3/a.pkg.tar.zst', 'sha256': 'b' * 64, 'size': 1},
            }}, 'signature': 'fixture'}
            path.write_text(json.dumps(manifest), encoding='utf-8')
            with self.assertRaises(ValueError):
                publisher.load_manifest(path)

    def test_state_deduplicates_same_commit_platform(self):
        with tempfile.TemporaryDirectory() as directory:
            state = Path(directory) / 'release-state.json'
            publisher.STATE = state
            value = {'platforms': {'desktop': {'abc': {'version': '1.2.3'}}}}
            state.write_text(json.dumps(value), encoding='utf-8')
            loaded = publisher.load_state()
            self.assertEqual(loaded['platforms']['desktop']['abc']['version'], '1.2.3')


if __name__ == '__main__':
    unittest.main()
