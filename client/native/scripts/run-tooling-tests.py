"""Run classified native tooling regressions once, with per-case process evidence.

No automatic discovery of credential-dependent signing tests. Release acceptance
continues to use its explicit owned-platform runners and actual package binaries.
"""
import argparse
from contextlib import contextmanager
import importlib.util
import json
import os
from pathlib import Path
import sys
import time
import unittest

CLASSIFICATIONS = {
    "test_actual_update_rejection.py": "portable",
    "test_dependency_audit.py": "portable",
    "test_fixture_networks.py": "portable",
    "test_live_update_inputs.py": "windows",
    "test_package_version.py": "portable",
    "test_package_receipt.py": "portable",
    "test_private_updater_guard.py": "portable",
    "test_runtime_package.py": "portable",
    "test_rust_runner.py": "portable",
    "test_signed_repack.py": "portable",
    "test_synthetic_update_pair.py": "portable",
    "test_windows_installer.py": "portable",
    "test_windows_update_workdir.py": "portable",
    "test_windows_version_resource.py": "portable",
    "test_tooling_runner.py": "portable",
    "test_activate_native_feed.py": "linux",
    "test_cargo_cache.py": "linux",
    "test_actual_update_harness.py": "linux",
    "test_installer_harness.py": "windows",
    "test_private_release_key.py": "windows",
    "test_private_release_source.py": "windows",
    "test_windows_signing.py": "windows",
    "test_windows_cargo_profile.py": "windows",
    "test_manifest_refresh.py": "linux",
    "test_installer_signing.py": "explicit-signing-credentials",
}


def selected_files(platform):
    allowed = {"portable", "windows" if platform == "win32" else "linux"}
    return [name for name, tier in CLASSIFICATIONS.items() if tier in allowed]


@contextmanager
def guard_state(root=None):
    cwd, environment, argv, paths = Path.cwd(), dict(os.environ), sys.argv[:], sys.path[:]
    modules = dict(sys.modules) if root else {}
    resolved_root = root.resolve() if root else None
    try:
        yield
    finally:
        os.chdir(cwd)
        os.environ.clear()
        os.environ.update(environment)
        sys.argv[:] = argv
        sys.path[:] = paths
        if root:
            for name, module in list(sys.modules.items()):
                if modules.get(name) is module:
                    continue
                origin = getattr(module, "__file__", None)
                if origin and Path(origin).resolve().is_relative_to(resolved_root):
                    if name in modules:
                        sys.modules[name] = modules[name]
                    else:
                        sys.modules.pop(name, None)


class TimedResult(unittest.TextTestResult):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, **kwargs)
        self.cases = []
        self.active = None
        self.state = None

    def startTest(self, test):
        self.started = time.monotonic()
        self.state = guard_state()
        self.state.__enter__()
        self.active = {"test": test.id(), "status": "PASS", "reason": None}
        super().startTest(test)

    def record(self, test, status, reason=None):
        if self.active is not None and self.active["test"] == test.id():
            self.active.update(status=status, reason=reason)
        else:
            # setUpClass/module errors happen before startTest; do not invent timing.
            self.cases.append({"test": test.id(), "status": status, "seconds": None, "reason": reason})

    def stopTest(self, test):
        if self.active is not None:
            self.active["seconds"] = round(time.monotonic() - self.started, 6)
            self.cases.append(self.active)
            self.active = None
        if self.state is not None:
            self.state.__exit__(None, None, None)
            self.state = None
        super().stopTest(test)

    def addSubTest(self, test, subtest, err):
        if err is not None:
            self.record(test, "FAIL", "subtest failure; see sanitized process log")
        super().addSubTest(test, subtest, err)

    def addSuccess(self, test):
        self.record(test, "PASS")
        super().addSuccess(test)

    def addError(self, test, err):
        self.record(test, "FAIL", "error; see sanitized process log")
        super().addError(test, err)

    def addFailure(self, test, err):
        self.record(test, "FAIL", "assertion failure; see sanitized process log")
        super().addFailure(test, err)

    def addSkip(self, test, reason):
        self.record(test, "SKIP", reason)
        super().addSkip(test, reason)

    def addExpectedFailure(self, test, err):
        self.record(test, "EXPECTED FAILURE", "expected failure")
        super().addExpectedFailure(test, err)

    def addUnexpectedSuccess(self, test):
        self.record(test, "FAIL", "unexpected success")
        super().addUnexpectedSuccess(test)


def run_tests(root, files, stream=None):
    cases = []
    exit_code = 0
    for filename in files:
        with guard_state(root):
            sys.path.insert(0, str(root))
            path = root / filename
            name = path.stem
            started = time.monotonic()
            try:
                spec = importlib.util.spec_from_file_location(name, path)
                module = importlib.util.module_from_spec(spec)
                sys.modules[name] = module
                spec.loader.exec_module(module)
                loaded = unittest.defaultTestLoader.loadTestsFromModule(module)
                if loaded.countTestCases() == 0:
                    raise ValueError("Tooling module contains no tests")
            except Exception as error:
                exit_code = 1
                reason = "module import/discovery failed: " + type(error).__name__
                cases.append({"test": name + "::import", "status": "FAIL", "reason": reason,
                              "seconds": round(time.monotonic() - started, 6)})
                (stream or sys.stderr).write(filename + ": " + reason + "\n")
                continue
            result = unittest.TextTestRunner(stream=stream, verbosity=2, resultclass=TimedResult).run(loaded)
            if not result.wasSuccessful():
                exit_code = 1
            cases.extend(result.cases)
    return exit_code, cases


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", default="artifacts/tooling-tests.json")
    parser.add_argument("--files", nargs="+", choices=list(CLASSIFICATIONS),
                        help="Explicit subset for comparable local measurements; omitted in standard verification")
    args = parser.parse_args()
    root = Path(__file__).resolve().parent
    output = root.parent / args.output
    if not output.resolve().is_relative_to((root.parent / "artifacts").resolve()):
        parser.error("Tooling evidence must remain under native/artifacts")
    started = time.monotonic()
    code, cases = run_tests(root, args.files or selected_files(sys.platform))
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(json.dumps({"source": "local-process", "platform": sys.platform,
                                  "exit_code": code, "seconds": round(time.monotonic() - started, 6),
                                  "tests": cases,
                                  "explicit_only": {name: tier for name, tier in CLASSIFICATIONS.items()
                                                    if tier.startswith("explicit-")}}, indent=2), encoding="utf-8")
    return code


if __name__ == "__main__":
    sys.exit(main())
