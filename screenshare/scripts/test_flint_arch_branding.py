"""Headless package-content fixture; does not install or run an application."""
import importlib.util
import json
from pathlib import Path
import tempfile
import tarfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]

class FlintArchBranding(unittest.TestCase):
    def test_launcher_and_icon_inventory(self):
        desktop = (ROOT / 'packaging/screenshare.desktop').read_text()
        self.assertIn('Exec=/usr/bin/flint\n', desktop)
        self.assertIn('TryExec=/usr/bin/flint\n', desktop)
        self.assertIn('Icon=flint\n', desktop)
        self.assertNotIn('orbitchat', desktop.lower())
        spec = importlib.util.spec_from_file_location('package_arch', ROOT / 'scripts/package-arch.py')
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        with tempfile.TemporaryDirectory() as temporary:
            stage = Path(temporary) / 'runtime'; stage.mkdir()
            for name in ['orbitchat-rust', 'orbitchat-update', 'LICENSE', 'THIRD-PARTY-NOTICES.md']:
                (stage / name).write_text('synthetic fixture only')
            (stage / 'screenshare.desktop').write_text(desktop)
            (stage / 'licenses').mkdir()
            (stage / 'build-identity.json').write_text(json.dumps({'application': {'version': '0.2.23'}, 'helper': {'version': '0.2.23'}}))
            template = (ROOT / 'packaging/PKGBUILD').read_text()
            release, = [line for line in template.splitlines() if line.startswith('pkgrel=')]
            self.assertRegex(release, r'^pkgrel=[1-9][0-9]*$')
            def makepkg(command, *, cwd, check):
                self.assertEqual(command, ['makepkg', '--noconfirm', '--nodeps'])
                recipe = (cwd / 'PKGBUILD').read_text()
                self.assertIn("'icons.tar'", recipe)
                self.assertIn(release, recipe.splitlines())
                with tarfile.open(cwd / 'icons.tar') as archive:
                    self.assertEqual(len(archive.getnames()), 8)
                    self.assertIn('hicolor/48x48/apps/flint.png', archive.getnames())
                    self.assertIn('hicolor/scalable/apps/flint.svg', archive.getnames())
                    self.assertTrue(archive.extractfile('hicolor/48x48/apps/flint.png').read().startswith(b'\x89PNG'))
                # Exercise package discovery only; this fixture is never delivered.
                (cwd / f"flint-chat-0.2.23-{release.removeprefix('pkgrel=')}-x86_64.pkg.tar.zst").write_bytes(b'fixture')
            with patch('sys.argv', ['package-arch.py', '--input', str(stage), '--output', str(Path(temporary) / 'out')]), patch.object(module.subprocess, 'run', side_effect=makepkg):
                module.main()

if __name__ == '__main__':
    unittest.main()
