"""Compile each Cargo test target once, then run UI binaries with one worker.

Independent library/integration suites use two workers. No test-name filters or
ignored-test changes are applied. Rust doctests remain a separate required pass.
"""
import argparse
import json
from pathlib import Path
import subprocess
import sys
import time


def test_artifacts(messages):
    artifacts, seen = [], set()
    for message in messages:
        executable = message.get("executable")
        if (message.get("reason") != "compiler-artifact" or not message.get("profile", {}).get("test")
                or not executable or executable in seen):
            continue
        seen.add(executable)
        target = message["target"]
        artifacts.append({"executable": executable, "name": target["name"], "kind": target["kind"],
                          "source": target.get("src_path"), "package": message.get("package_id"),
                          "manifest_path": message.get("manifest_path"),
                          "threads": 1 if "bin" in target["kind"] else 2})
    return artifacts


def run_child(command, root):
    started = time.monotonic()
    entry = {"command": command, "cwd": str(root)}
    try:
        code = subprocess.run(command, cwd=root).returncode
        entry.update(exit_code=code, child_exit_code=code)
    except OSError as error:
        entry.update(exit_code=1, child_exit_code=None, error=type(error).__name__)
    entry["seconds"] = round(time.monotonic() - started, 6)
    return entry


def compile_tests(root, command):
    started = time.monotonic()
    entry = {"stage": "compile", "command": command, "cwd": str(root)}
    messages = []
    protocol_error = False
    try:
        with subprocess.Popen(command, cwd=root, stdout=subprocess.PIPE, text=True, encoding="utf-8") as build:
            for line in build.stdout:
                try:
                    message = json.loads(line)
                    if not isinstance(message, dict):
                        raise ValueError("Expected a Cargo object")
                except ValueError:
                    protocol_error = True
                    continue
                if message.get("reason") == "compiler-message":
                    rendered = message.get("message", {}).get("rendered")
                    if rendered:
                        sys.stderr.write(rendered)
                else:
                    messages.append(message)
            code = build.wait()
        entry.update(exit_code=code or (1 if protocol_error else 0), child_exit_code=code)
        if protocol_error:
            entry["error"] = "invalid Cargo JSON protocol"
    except OSError as error:
        entry.update(exit_code=1, child_exit_code=None, error=type(error).__name__)
    entry["seconds"] = round(time.monotonic() - started, 6)
    return entry, messages


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", default="artifacts/rust-tests.json")
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    output = root / args.output
    if not output.resolve().is_relative_to((root / "artifacts").resolve()):
        parser.error("Rust process evidence must remain under native/artifacts")
    output.parent.mkdir(parents=True, exist_ok=True)
    checks = []

    def save(code=None):
        output.write_text(json.dumps({"source": "local-process", "platform": sys.platform,
                                      "exit_code": code, "checks": checks}, indent=2), encoding="utf-8")

    command = ["cargo", "test", "--workspace", "--no-run", "--locked", "--message-format=json"]
    save()
    entry, messages = compile_tests(root, command)
    checks.append(entry)
    code = entry["exit_code"]
    save(code if code else None)
    if code:
        return code
    artifacts = test_artifacts(messages)
    if not artifacts:
        checks.append({"stage": "discovery", "exit_code": 1, "error": "Cargo produced no test executables"})
        save(1)
        return 1
    for target in artifacts:
        command = [target["executable"], "--test-threads=" + str(target["threads"])]
        print("RUN Rust target:", target["name"], target["kind"], flush=True)
        cwd = Path(target["manifest_path"]).parent if target["manifest_path"] else root
        entry = run_child(command, cwd)
        entry.update(stage="test", target=target)
        checks.append(entry)
        code = entry["exit_code"]
        save(code if code else None)
        if code:
            return code
    command = ["cargo", "test", "--workspace", "--doc", "--locked"]
    entry = run_child(command, root)
    entry["stage"] = "doctest"
    checks.append(entry)
    code = entry["exit_code"]
    save(code)
    return code


if __name__ == "__main__":
    sys.exit(main())
