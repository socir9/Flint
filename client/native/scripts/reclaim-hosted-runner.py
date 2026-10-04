"""Remove unused preinstalled SDKs only on an ephemeral GitHub Linux runner."""
import os
from pathlib import Path
import subprocess
import sys

if not (sys.platform == "linux" and os.environ.get("GITHUB_ACTIONS") == "true"
        and os.environ.get("RUNNER_ENVIRONMENT") == "github-hosted"
        and os.environ.get("RUNNER_OS") == "Linux"):
    raise SystemExit("Hosted-runner SDK reclamation is refused outside GitHub-hosted Linux")
subprocess.run(["df", "-h", os.environ["GITHUB_WORKSPACE"]], check=True)
for name in ["/usr/local/lib/android", "/opt/ghc"]:
    directory = Path(name)
    if not directory.exists():
        continue
    if directory.is_symlink() or directory.resolve() != directory:
        raise SystemExit("Unexpected preinstalled SDK path; refusing recursive removal")
    subprocess.run(["sudo", "du", "-sh", name], check=True)
    subprocess.run(["sudo", "rm", "-rf", "--", name], check=True)
subprocess.run(["df", "-h", os.environ["GITHUB_WORKSPACE"]], check=True)
print("Removed only unused Android/Haskell runner SDKs; test results, packages, caches and historical GitHub artifacts were retained")
