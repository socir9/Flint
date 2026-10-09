from __future__ import annotations

import copy
import json
import subprocess
import sys
from pathlib import Path

from scripts.prepare_upload_policy_config import candidate_config


def config() -> dict:
    return {
        "services": {
            "api": {
                "image": "previous-image",
                "build": "./server",
                "read_only": True,
                "environment": {
                    "ORBITCHAT_MALWARE_SCANNER_MODE": "clamav",
                    "PRIVATE_FIXTURE": "$literal-value",
                },
                "depends_on": {
                    "clamav": {"condition": "service_healthy"},
                    "redis": {"condition": "service_healthy"},
                },
                "volumes": ["spool:/var/lib/orbitchat/upload-spool"],
            },
            "clamav": {"image": "scanner-image"},
            "redis": {"image": "redis-image"},
        },
        "volumes": {"spool": {"external": True}},
        "networks": {"backend": {"external": True}},
    }


def test_candidate_changes_only_api_image_and_scanner_policy() -> None:
    original = config()
    snapshot = copy.deepcopy(original)
    result = candidate_config(original, "sha256:" + "a" * 64)
    assert original == snapshot
    expected = copy.deepcopy(original)
    expected["services"]["api"]["image"] = "sha256:" + "a" * 64
    del expected["services"]["api"]["build"]
    del expected["services"]["api"]["depends_on"]["clamav"]
    expected["services"]["api"]["environment"]["ORBITCHAT_MALWARE_SCANNER_MODE"] = "disabled"
    assert result == expected


def test_config_helper_exclusive_output_and_secret_free_receipt(tmp_path: Path) -> None:
    source, output = tmp_path / "current.json", tmp_path / "candidate.json"
    source.write_text(json.dumps(config()))
    command = [
        sys.executable,
        "scripts/prepare_upload_policy_config.py",
        "--current-config",
        str(source),
        "--output",
        str(output),
        "--image-id",
        "sha256:" + "a" * 64,
    ]
    first = subprocess.run(command, capture_output=True, text=True, check=False)
    assert first.returncode == 0, first.stderr
    assert "$literal-value" not in first.stdout and "PRIVATE_FIXTURE" not in first.stdout
    saved = output.read_bytes()
    assert output.stat().st_mode & 0o777 == 0o600
    second = subprocess.run(command, capture_output=True, text=True, check=False)
    assert second.returncode != 0
    assert output.read_bytes() == saved
    assert (
        json.loads(output.read_text())["services"]["api"]["environment"]["PRIVATE_FIXTURE"]
        == "$literal-value"
    )
