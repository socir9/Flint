"""Build a reviewed API-only Compose candidate; never invokes Docker or remote hosts.

Input must be the resolved, currently deployed Compose JSON. It can contain secrets;
keep input/output in the operator's protected deployment state, never in the repository.
"""

from __future__ import annotations

import argparse
import copy
import hashlib
import json
import os
import re
from pathlib import Path
from typing import Any


def candidate_config(config: dict[str, Any], image: str) -> dict[str, Any]:
    if not re.fullmatch(r"sha256:[a-f0-9]{64}", image):
        raise ValueError("image must be a locally verified immutable sha256 image ID")
    result = copy.deepcopy(config)
    service = result["services"]["api"]
    if not isinstance(service, dict) or not isinstance(service.get("environment"), dict):
        raise ValueError("input must be resolved Compose JSON with an API environment mapping")
    service["image"] = image
    service.pop("build", None)
    service["environment"]["ORBITCHAT_MALWARE_SCANNER_MODE"] = "disabled"
    dependencies = service.get("depends_on", {})
    if not isinstance(dependencies, dict):
        raise ValueError("input must have a resolved depends_on mapping")
    dependencies.pop("clamav", None)
    # Scanner service, volumes, networks and all other services are retained byte-for-value.
    # Activation must target only api with --no-deps; the operator stops clamav after readiness.
    return result


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--current-config", type=Path, required=True)
    parser.add_argument("--image-id", required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    raw = args.current_config.read_bytes()
    result = candidate_config(json.loads(raw), args.image_id)
    encoded = (json.dumps(result, indent=2) + "\n").encode()
    # Exclusive create prevents overwriting the recovery checkpoint; output stays local.
    descriptor = os.open(args.output, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    with os.fdopen(descriptor, "wb") as output:
        output.write(encoded)
    print(
        json.dumps(
            {
                "input_sha256": hashlib.sha256(raw).hexdigest(),
                "candidate_sha256": hashlib.sha256(encoded).hexdigest(),
                "policy": "disabled",
                "migration": "20261009_0013",
            }
        )
    )


if __name__ == "__main__":
    main()
