'''Validate the three Compose debug APKs without installing or publishing them.'''
import json
import os
from pathlib import Path
import re
import subprocess


def check_apks(folder, aapt):
    metadata = json.loads((folder / "output-metadata.json").read_text(encoding="utf-8"))
    if metadata["applicationId"] != "dev.flint.kotlin" or metadata["variantName"] != "debug":
        raise ValueError("Unexpected Android app or variant")
    versions = set()
    abis = []
    for item in metadata["elements"]:
        abi, = [f["value"] for f in item["filters"] if f["filterType"] == "ABI"]
        path = folder / item["outputFile"]
        if path.parent != folder or path.is_symlink() or path.suffix != ".apk":
            raise ValueError("Unexpected APK path")
        code, name = item["versionCode"], item["versionName"]
        if code <= 0 or not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", name):
            raise ValueError("Invalid Android version")
        report = subprocess.check_output([aapt, "dump", "badging", path], encoding="utf-8")
        package = f"package: name='dev.flint.kotlin' versionCode='{code}' versionName='{name}'"
        if not report.startswith(package) or f"native-code: '{abi}'" not in report.splitlines():
            raise ValueError(f"Package metadata mismatch for {abi}")
        abis.append(abi)
        versions.add((name, code))
    if sorted(abis) != ["arm64-v8a", "armeabi-v7a", "x86_64"] or len(versions) != 1:
        raise ValueError("Expected three ABI splits of the same version")
    name, code = versions.pop()
    return f"Android debug {name} (versionCode {code}) verified for {', '.join(sorted(abis))}"


if __name__ == "__main__":
    sdk = Path(os.environ["ANDROID_HOME"])
    tool = sdk / "build-tools/35.0.0" / ("aapt.exe" if os.name == "nt" else "aapt")
    message = check_apks(Path("screenshare/android/kotlin/app/build/outputs/apk/debug"), tool)
    print(message)
    if "GITHUB_STEP_SUMMARY" in os.environ:
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as summary:
            print(message, file=summary)
