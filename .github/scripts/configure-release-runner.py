"""Configure an extracted GitHub runner in an already restricted runner group."""
import argparse
import os
from pathlib import Path
import platform
import shutil
import subprocess

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("role", choices=["signer", "publisher"])
parser.add_argument("directory", type=Path)
parser.add_argument("--restricted-group", required=True, help="Group restricted to the main release workflow")
args = parser.parse_args()
windows = args.role == "signer"
root = args.directory.resolve(strict=True)
if args.restricted_group.lower() == "default" or not args.restricted_group.strip():
    parser.error("A dedicated workflow-restricted runner group is required")
if platform.system() != ("Windows" if windows else "Linux") or platform.machine().lower() not in ("amd64", "x86_64"):
    parser.error("Use Windows x64 for signing and Arch Linux x64 for packaging/publication")
if (root / ".runner").exists():
    parser.error("Use a fresh directory. Do not repurpose the CodeQL runner.")
tools = ["rustup", "cargo", "git", "python"] + (["pwsh", "java"] if windows else ["ssh", "scp", "makepkg", "python3"])
for tool in tools:
    if not shutil.which(tool):
        parser.error(f"Missing {tool}")
if windows:
    private = Path(os.environ["LOCALAPPDATA"]) / "OrbitChat/PrivateRelease"
    for file in ("android/flint-release.jks", "android/signer.credential.xml", "20261006/metadata-key.dpapi"):
        if not (private / file).is_file():
            parser.error("Missing signing material in current Windows profile")
    subprocess.run(["pwsh", "-NoProfile", "-Command",
                    r"if (!(Get-Item Cert:\CurrentUser\My\2A249F8D5F61A1D1044DFEFF062749295B651F16 -ErrorAction Stop).HasPrivateKey) {exit 1}"], check=True)
elif os.geteuid() == 0:
    parser.error("Use a dedicated non-root account")
labels = "flint-release" if windows else "flint-release,flint-publisher"
config = root / ("config.cmd" if windows else "config.sh")
subprocess.run([str(config), "--url", "https://github.com/socir9/Flint",
                "--runnergroup", args.restricted_group, "--labels", labels,
                "--name", "flint-" + args.role], cwd=root, check=True)
