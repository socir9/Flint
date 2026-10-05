"""Audit evidence must reject hidden/incomplete security findings."""
import copy
import importlib.util
from pathlib import Path
import unittest

spec = importlib.util.spec_from_file_location('dependency_audit', Path(__file__).with_name('audit-dependencies.py'))
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


class AuditEvidenceTests(unittest.TestCase):
    def test_rust_report_cannot_ignore_or_filter_vulnerabilities(self):
        clean = {'database': {'last-commit': 'a' * 40}, 'lockfile': {'dependency-count': 854},
                 'settings': {'ignore': [], 'target_os': [], 'target_arch': [], 'severity': None,
                              'informational_warnings': ['unmaintained', 'unsound', 'notice']},
                 'vulnerabilities': {'found': False, 'count': 0, 'list': []}}
        module.validate_report('rust', clean)
        for mutation in ('ignore', 'target_os', 'target_arch', 'severity', 'severity-missing',
                         'warning-filter', 'unsound', 'vulnerabilities', 'database'):
            bad = copy.deepcopy(clean)
            if mutation == 'severity-missing':
                del bad['settings']['severity']
            elif mutation == 'warning-filter':
                bad['settings']['informational_warnings'] = ['unmaintained']
            elif mutation == 'severity':
                bad['settings']['severity'] = 'high'
            elif mutation == 'unsound':
                bad['warnings'] = {'unsound': [{'id': 'security finding'}]}
            elif mutation in bad['settings']:
                bad['settings'][mutation] = ['hidden']
            elif mutation == 'vulnerabilities':
                bad[mutation] = {'found': True, 'count': 1, 'list': [{'id': 'security finding'}]}
            else:
                del bad[mutation]
            with self.subTest(mutation=mutation), self.assertRaises((ValueError, KeyError)):
                module.validate_report('rust', bad)

    def test_npm_report_requires_actual_metadata_and_rejects_high(self):
        clean = {'metadata': {'vulnerabilities': {'high': 0, 'critical': 0}}}
        module.validate_report('npm', clean)
        for bad in ({'error': {'message': 'network unavailable'}},
                    {'metadata': {'vulnerabilities': {'high': 1, 'critical': 0}}},
                    {'metadata': {'vulnerabilities': {'high': 0, 'critical': 1}}}):
            with self.subTest(bad=bad), self.assertRaises((ValueError, KeyError)):
                module.validate_report('npm', bad)


if __name__ == '__main__':
    unittest.main()
