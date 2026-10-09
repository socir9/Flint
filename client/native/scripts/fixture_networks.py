"""Release only empty networks belonging to one recorded native fixture.

Containers, volumes, images and evidence remain intact. This is not docker prune.
"""
import json
import re
import subprocess
from pathlib import Path


def repair_subnet(output, explicit, repair):
    if explicit or not repair:
        return explicit
    recorded = Path(output) / 'compose.native.json'
    if not recorded.is_file():
        return None
    config = json.loads(recorded.read_text(encoding='utf-8'))
    networks = config.get('networks', {}).get('dev', {}).get('ipam', {}).get('config', [])
    if not networks:
        return None
    if len(networks) != 1 or not isinstance(networks[0].get('subnet'), str):
        raise ValueError('Expected one recorded owned fixture subnet')
    return networks[0]['subnet']


def release_empty_networks(project, read=subprocess.check_output, run=subprocess.run):
    if not re.fullmatch(r"orbitchat-rust-[0-9a-f]{10}", project):
        raise ValueError("Only an explicitly owned native fixture is supported")
    networks = read(["docker", "network", "ls", "--filter",
                     "label=com.docker.compose.project=" + project, "--format", "{{.ID}}"], text=True).split()
    removed = []
    for network in networks:
        if not re.fullmatch(r"[0-9a-f]{12,64}", network):
            raise ValueError("Invalid Docker network identity")
        data = json.loads(read(["docker", "network", "inspect", network], text=True))[0]
        if data.get("Labels", {}).get("com.docker.compose.project") != project:
            raise ValueError("Network ownership differs from the fixture")
        if data.get("Containers") != {}:
            raise RuntimeError("Fixture network still has endpoints; preserved")
        run(["docker", "network", "rm", network], check=True)
        removed.append(network)
    return removed
