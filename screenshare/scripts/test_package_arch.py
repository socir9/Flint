import contextlib
import importlib.util
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

SPEC = importlib.util.spec_from_file_location('packager', Path(__file__).with_name('package-arch.py'))
packager = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(packager)


class ArchPackageTests(unittest.TestCase):
    def fixture(self, root):
        stage = root / 'runtime'
        stage.mkdir()
        for name in ['orbitchat-rust', 'orbitchat-update', 'LICENSE', 'THIRD-PARTY-NOTICES.md']:
            (stage / name).write_bytes(name.encode())
        (stage / 'screenshare.desktop').write_text((packager.ROOT / 'packaging/screenshare.desktop').read_text())
        (stage / 'build-identity.json').write_text(json.dumps({'application': {'version': '0.2.23'}, 'helper': {'version': '0.2.23'}}))
        (stage / 'licenses').mkdir()
        (stage / 'licenses' / 'notice').write_text('fixture license')
        return stage

    def test_both_variants_prepare_licenses_once_and_keep_inputs(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            stage = self.fixture(root)
            original_desktop = (stage / 'screenshare.desktop').read_text()
            seen = []
            def makepkg(command, cwd, check):
                self.assertEqual(command, ['makepkg', '--noconfirm', '--nodeps'])
                template = (cwd / 'PKGBUILD').read_text()
                name = 'orbitchat-rust' if cwd.name == 'bridge' else 'flint-chat'
                self.assertIn('pkgname=' + name, template)
                self.assertIn('pkgver=0.2.23', template)
                dependencies = next(line for line in template.splitlines() if line.startswith("depends=("))
                self.assertIn("'pipewire-audio'", dependencies, f"{name} must install pw-cat")
                self.assertNotIn('sha256sums=()', template)
                desktop = (cwd / 'screenshare.desktop').read_text()
                executable = 'orbitchat-rust' if cwd.name == 'bridge' else 'flint'
                self.assertIn(f'Exec=/usr/bin/{executable}\n', desktop)
                self.assertIn(f'TryExec=/usr/bin/{executable}\n', desktop)
                icon = 'applications-internet' if cwd.name == 'bridge' else 'flint'
                self.assertIn(f'Icon={icon}\n', desktop)
                self.assertEqual((cwd / 'icons.tar').exists(), cwd.name != 'bridge')
                seen.append((cwd / 'licenses.tar').stat().st_ino)
                (cwd / (name + '-0.2.23-1-x86_64.pkg.tar.zst')).write_bytes(b'fixture-package')
            with patch('sys.argv', ['package-arch.py', '--input', str(stage), '--output', str(root / 'packages'), '--with-updater-bridge']), patch.object(packager.subprocess, 'run', side_effect=makepkg), contextlib.redirect_stdout(io.StringIO()) as output:
                packager.main()
            self.assertEqual(len(json.loads(output.getvalue())['artifacts']), 2)
            self.assertEqual(seen[0], seen[1], 'Both variants must share one owned license archive')
            self.assertEqual((stage / 'screenshare.desktop').read_text(), original_desktop)

    def test_dry_run_no_output_or_makepkg(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            stage = self.fixture(root)
            with patch('sys.argv', ['package-arch.py', '--input', str(stage), '--output', str(root / 'packages'), '--dry-run']), patch.object(packager.subprocess, 'run') as build, contextlib.redirect_stdout(io.StringIO()):
                packager.main()
            build.assert_not_called()
            self.assertFalse((root / 'packages').exists())

    def test_existing_output_preserved(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            stage = self.fixture(root)
            with patch('sys.argv', ['package-arch.py', '--input', str(stage), '--output', str(stage)]), self.assertRaises(SystemExit):
                packager.main()
            self.assertTrue((stage / 'orbitchat-rust').exists())


if __name__ == '__main__':
    unittest.main()
