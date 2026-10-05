"""Negative coverage for legacy payload detection, including nested license-looking paths."""
import importlib.util
from pathlib import Path
import unittest

spec = importlib.util.spec_from_file_location('runtime_audit', Path(__file__).with_name('audit-runtime-package.py'))
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


class PayloadTests(unittest.TestCase):
    def test_rejects_runtime_at_any_depth_case_and_extension(self):
        for name in ['orbitchat/Node.EXE', 'licenses/electron/app.asar', 'renderer/APP.JS', 'usr/lib/libnode.dll',
                     'foo/node_modules/bar/LICENSE', 'usr/share/index.html', 'app.cjs', 'app.mjs', 'x/addon.node']:
            with self.subTest(name=name), self.assertRaises(ValueError):
                module.audit_names(['orbitchat.exe', name])

    def test_native_libraries_and_dependency_notices_are_allowed(self):
        module.audit_names(['orbitchat.exe', 'orbitchat-update.exe', 'bin/gstapp.dll', 'LICENSES/reactor/LICENSE',
                            'usr/bin/orbitchat-rust', 'native-install.json', 'licenses/web-sys/LICENSE-MIT'])


if __name__ == '__main__':
    unittest.main()
