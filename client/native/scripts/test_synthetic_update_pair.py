"""Fixture-pair provenance and CLI guards; no builds, containers or installed apps."""

import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch


SCRIPTS = Path(__file__).resolve().parent
E2E = runpy.run_path(str(SCRIPTS / 'actual-update-e2e.py'))


def source_fixture(root, version='0.1.3'):
    (root / 'update-helper').mkdir()
    for file, name in [(root / 'Cargo.toml', 'orbitchat'),
                       (root / 'update-helper/Cargo.toml', 'orbitchat-update')]:
        file.write_text(f'[package]\nname = "{name}"\nversion = "{version}"\n'
                        f'[dependencies.fixture]\nversion = "{version}"\n', encoding='utf-8')
    (root / 'Cargo.lock').write_text(''.join(
        f'[[package]]\nname = "{name}"\nversion = "{version}"\n\n'
        for name in ['orbitchat', 'orbitchat-update', 'other-package']), encoding='utf-8')
    return [root / 'Cargo.toml', root / 'update-helper/Cargo.toml', root / 'Cargo.lock']


class SyntheticUpdatePairTests(unittest.TestCase):
    def test_new_source_still_requires_explicit_synthetic_pair(self):
        versions = E2E['preparation_versions']
        self.assertEqual(versions('0.1.0', False), ['0.1.0', '0.1.1'])
        self.assertEqual(versions('0.1.3', True), ['0.1.3'])
        with self.assertRaisesRegex(RuntimeError, 'qualified historical/current'):
            versions('0.1.3', False)
        self.assertEqual(versions('0.1.3', False, True), ['0.1.0', '0.1.1'])
        with self.assertRaises(RuntimeError):
            versions('0.1.3', True, True)

    def test_cli_rejects_private_prebuilt_installed_and_current_only_combinations(self):
        combinations = [
            ['--private-policy', 'unused.json'],
            ['--prepare-current-only', '--prepare-only'],
            ['--prebuilt-series', 'unused'],
            ['--installed-setup', 'unused.exe'],
            ['--companion-series', 'unused'],
            ['--published-series', 'unused'],
            ['--private-key-stdin'],
            ['--installer-feed-isolation'],
            ['--wrong-cert-thumbprint', 'unused'],
        ]
        for flags in combinations:
            with self.subTest(flags=flags), \
                    patch.object(sys, 'argv', ['actual-update-e2e.py', 'windows',
                                               '--series', 'unit-unused', '--synthetic-pair', *flags]), \
                    patch.object(subprocess, 'run') as run, \
                    patch.object(subprocess, 'check_output') as output:
                with self.assertRaisesRegex(RuntimeError, 'fixture-only'):
                    E2E['main']()
                run.assert_not_called()
                output.assert_not_called()

    def test_synthetic_rewrites_exact_source_versions_and_keeps_dependencies(self):
        for target in ['0.1.0', '0.1.1']:
            with self.subTest(target=target), tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary)
                source_fixture(root, '0.1.3+review.1')
                E2E['rewrite_pair_versions'](root, target, '0.1.3+review.1', True)
                for file in [root / 'Cargo.toml', root / 'update-helper/Cargo.toml']:
                    text = file.read_text()
                    self.assertIn(f'\nversion = "{target}"\n[dependencies.fixture]', text)
                    self.assertIn('[dependencies.fixture]\nversion = "0.1.3+review.1"', text)
                lock = (root / 'Cargo.lock').read_text()
                for name in ['orbitchat', 'orbitchat-update']:
                    self.assertIn(f'name = "{name}"\nversion = "{target}"', lock)
                self.assertIn('name = "other-package"\nversion = "0.1.3+review.1"', lock)

    def test_default_source_rewrite_cannot_relabel_newer_source(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            files = source_fixture(root)
            original = {path: path.read_bytes() for path in files}
            with self.assertRaisesRegex(RuntimeError, 'expected base'):
                E2E['rewrite_pair_versions'](root, '0.1.0', '0.1.3')
            self.assertEqual(original, {path: path.read_bytes() for path in files})

    def test_legacy_pair_rewrite_still_accepts_its_original_baseline(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            source_fixture(root, '0.1.0')
            E2E['rewrite_pair_versions'](root, '0.1.1', '0.1.0')
            self.assertIn('version = "0.1.1"', (root / 'Cargo.toml').read_text())

    def test_mismatched_helper_lock_or_duplicate_lock_prevents_partial_rewrite(self):
        for mismatch in ['helper', 'lock', 'duplicate-lock']:
            with self.subTest(mismatch=mismatch), tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary)
                files = source_fixture(root)
                file = root / ('update-helper/Cargo.toml' if mismatch == 'helper' else 'Cargo.lock')
                text = file.read_text()
                if mismatch == 'duplicate-lock':
                    text += '[[package]]\nname = "orbitchat"\nversion = "0.1.3"\n'
                else:
                    text = text.replace('version = "0.1.3"', 'version = "0.1.2"', 1)
                file.write_text(text, encoding='utf-8')
                original = {path: path.read_bytes() for path in files}
                with self.assertRaises(RuntimeError):
                    E2E['rewrite_pair_versions'](root, '0.1.0', '0.1.3', True)
                self.assertEqual(original, {path: path.read_bytes() for path in files})

    def test_arch_wrapper_passes_explicit_flag_to_owned_guest(self):
        commands = []

        def output(command, **kwargs):
            self.assertEqual(command[0], 'git')
            return 'a' * 40 if command[1] == 'rev-parse' else ''

        def run(command, **kwargs):
            commands.append(command)
            return subprocess.CompletedProcess(command, 0)

        with patch.object(sys, 'argv', ['actual-update-arch.py', '--series', 'unit-unused',
                                        '--synthetic-pair']), \
                patch.dict(os.environ, {'ORBITCHAT_NATIVE_TARGET_VOLUME': 'orbitchat-rust-ci-unit-target',
                                        'ORBITCHAT_NATIVE_CARGO_VOLUME': 'orbitchat-rust-ci-unit-cargo',
                                        'ORBITCHAT_ARCH_BUILD_JOBS': '1'}), \
                patch.object(subprocess, 'check_output', output), \
                patch.object(subprocess, 'run', run):
            with self.assertRaises(SystemExit) as exited:
                runpy.run_path(str(SCRIPTS / 'actual-update-arch.py'), run_name='__main__')
        self.assertEqual(exited.exception.code, 0)
        self.assertEqual(commands[0][:2], ['docker', 'run'])
        self.assertEqual(commands[0].count('--synthetic-pair'), 1)
        self.assertIn('scripts/actual-update-e2e.py', commands[0])
        self.assertNotIn('--private-key-stdin', commands[0])

    def test_arch_rejects_private_and_prebuilt_before_any_subprocess(self):
        for flags in [['--private-policy', 'unused.json'], ['--prebuilt-series', 'unused']]:
            with self.subTest(flags=flags), \
                    patch.object(sys, 'argv', ['actual-update-arch.py', '--series', 'unit-unused',
                                               '--synthetic-pair', *flags]), \
                    patch.object(subprocess, 'run') as run, \
                    patch.object(subprocess, 'check_output') as output:
                with self.assertRaisesRegex(RuntimeError, 'fixture-only'):
                    runpy.run_path(str(SCRIPTS / 'actual-update-arch.py'), run_name='__main__')
                run.assert_not_called()
                output.assert_not_called()


if __name__ == '__main__':
    unittest.main(verbosity=2)
