from __future__ import annotations

from collections.abc import Mapping
from dataclasses import dataclass
from os import environ
from pathlib import Path
from typing import Literal

NetworkProtocol = Literal["auto", "pcp", "natpmp", "upnp"]


def _read_bool(values: Mapping[str, str], name: str, default: bool = False) -> bool:
    raw = values.get(name)
    if raw is None:
        return default
    normalized = raw.casefold()
    if normalized in {"1", "true", "yes", "on"}:
        return True
    if normalized in {"0", "false", "no", "off"}:
        return False
    raise ValueError(f"{name} must be a boolean")


@dataclass(frozen=True, slots=True)
class NetworkSettings:
    automap_enabled: bool = False
    automap_required: bool = False
    automap_protocol: NetworkProtocol = "auto"
    lease_seconds: int = 900
    firewall_managed: bool = False
    real_router_smoke_enabled: bool = False
    external_host: str = "ghostdrive.zapto.org"
    state_path: Path = Path("/var/lib/orbitchat-network/state.json")
    pcp_client_path: Path = Path("/usr/local/bin/orbitchat-pcpctl")
    upnp_client_path: Path = Path("/usr/local/bin/orbitchat-upnpctl")

    def __post_init__(self) -> None:
        if self.automap_protocol not in {"auto", "pcp", "natpmp", "upnp"}:
            raise ValueError("unsupported automap protocol")
        if not 120 <= self.lease_seconds <= 86400:
            raise ValueError("network mapping lease must be between 120 and 86400 seconds")
        if self.external_host != "ghostdrive.zapto.org":
            raise ValueError("the production external host must be ghostdrive.zapto.org")
        if self.automap_required and not self.automap_enabled:
            raise ValueError("required automapping cannot be disabled")
        if self.firewall_managed and not self.automap_enabled:
            raise ValueError("managed firewall rules require automapping to be enabled")

    @classmethod
    def from_env(cls, values: Mapping[str, str] | None = None) -> NetworkSettings:
        source = values if values is not None else environ
        protocol = source.get("ORBITCHAT_NETWORK_AUTOMAP_PROTOCOL", "auto").casefold()
        if protocol not in {"auto", "pcp", "natpmp", "upnp"}:
            raise ValueError(
                "ORBITCHAT_NETWORK_AUTOMAP_PROTOCOL must be auto, pcp, natpmp, or upnp"
            )
        try:
            lease_seconds = int(source.get("ORBITCHAT_NETWORK_AUTOMAP_LEASE_SECONDS", "900"))
        except ValueError as exc:
            raise ValueError("ORBITCHAT_NETWORK_AUTOMAP_LEASE_SECONDS must be an integer") from exc
        return cls(
            automap_enabled=_read_bool(source, "ORBITCHAT_NETWORK_AUTOMAP_ENABLED"),
            automap_required=_read_bool(source, "ORBITCHAT_NETWORK_AUTOMAP_REQUIRED"),
            automap_protocol=protocol,  # type: ignore[arg-type]
            lease_seconds=lease_seconds,
            firewall_managed=_read_bool(source, "ORBITCHAT_NETWORK_FIREWALL_MANAGED"),
            real_router_smoke_enabled=_read_bool(source, "ORBITCHAT_NETWORK_REAL_ROUTER_SMOKE"),
            external_host=source.get("ORBITCHAT_NETWORK_EXTERNAL_HOST", "ghostdrive.zapto.org"),
            state_path=Path(
                source.get(
                    "ORBITCHAT_NETWORK_STATE_PATH",
                    "/var/lib/orbitchat-network/state.json",
                )
            ),
            pcp_client_path=Path(
                source.get("ORBITCHAT_NETWORK_PCP_CLIENT", "/usr/local/bin/orbitchat-pcpctl")
            ),
            upnp_client_path=Path(
                source.get("ORBITCHAT_NETWORK_UPNP_CLIENT", "/usr/local/bin/orbitchat-upnpctl")
            ),
        )
