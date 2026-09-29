from __future__ import annotations

import argparse
from copy import deepcopy
from pathlib import Path
from typing import Any, cast

import yaml

from orbitchat.app import create_app
from orbitchat.config import Settings

UUID_EXAMPLE = "019f5b20-0000-7000-8000-000000000001"
DATETIME_EXAMPLE = "2026-07-13T10:00:00Z"
ERROR_CODE_EXAMPLES = {
    "400": "invalid_request",
    "401": "authentication_required",
    "403": "permission_denied",
    "404": "not_found",
    "409": "resource_conflict",
    "413": "request_too_large",
    "422": "validation_failed",
    "429": "rate_limited",
    "503": "service_unavailable",
}


def _string_example(name: str, schema: dict[str, Any]) -> str:
    if schema.get("format") == "uuid":
        return UUID_EXAMPLE
    if schema.get("format") == "date-time":
        return DATETIME_EXAMPLE
    if "machine-readable" in str(schema.get("description", "")):
        return "validation_failed"
    known = {
        "username": "ada.lovelace",
        "display_name": "Ada Lovelace",
        "password": "correct horse battery staple",
        "current_password": "correct horse battery staple",
        "new_password": "new correct horse battery staple",
        "device_name": "Ada's desktop",
        "name": "Orbital Station",
        "description": "A community for the OrbitChat crew",
        "bio": "Computing pioneer",
        "status_text": "Building the Analytical Engine",
        "accent_color": "#A1B2C3",
        "code": "orbit-crew-2026",
        "topic": "Mission coordination",
        "access_token": "eyJhbGciOiJIUzI1NiJ9.redacted.signature",
        "token_type": "Bearer",
        "request_id": UUID_EXAMPLE,
        "message": "Request could not be completed",
        "filename": "orbit.png",
        "content_type": "image/png",
        "claimed_content_type": "image/png",
        "detected_content_type": "image/png",
        "checksum_sha256": "0" * 64,
        "upload_method": "POST",
        "upload_url": "http://localhost:9000/orbitchat",
        "download_path": f"/api/v1/uploads/{UUID_EXAMPLE}/content",
        "server_url": "ws://localhost:7880",
        "participant_token": "eyJhbGciOiJIUzI1NiJ9.livekit-redacted.signature",
        "room_name": ("oc_v1_vc_019f5b20000070008000000000000030_019f5b20000070008000000000000001"),
        "participant_identity": (
            "oc_u_019f5b20000070008000000000000001_s_019f5b20000070008000000000000002"
        ),
        "codec": "opus",
        "mime_type": "audio/ogg",
        "idempotency_key": "019f5b20-message-send-1",
        "client_nonce": "optimistic-message-1",
    }
    if name in known:
        return known[name]
    if schema.get("enum"):
        return str(schema["enum"][0])
    return "example"


def _example(
    schema: dict[str, Any], components: dict[str, Any], *, name: str = "value", depth: int = 0
) -> Any:
    if depth > 8:
        return None
    if "$ref" in schema:
        ref_name = str(schema["$ref"]).rsplit("/", 1)[-1]
        target = cast(dict[str, Any], components.get(ref_name, {}))
        return _example(target, components, name=name, depth=depth + 1)
    options = schema.get("anyOf") or schema.get("oneOf")
    if options:
        selected = next((option for option in options if option.get("type") != "null"), options[0])
        return _example(cast(dict[str, Any], selected), components, name=name, depth=depth + 1)
    if "example" in schema:
        return schema["example"]
    if schema.get("examples"):
        return schema["examples"][0]
    if "default" in schema:
        return schema["default"]
    schema_type = schema.get("type")
    if schema_type == "object" or "properties" in schema:
        properties = cast(dict[str, dict[str, Any]], schema.get("properties", {}))
        required = set(cast(list[str], schema.get("required", [])))
        return {
            property_name: _example(
                property_schema,
                components,
                name=property_name,
                depth=depth + 1,
            )
            for property_name, property_schema in properties.items()
            if property_name in required or property_schema.get("default") is not None
        }
    if schema_type == "array":
        item_schema = cast(dict[str, Any], schema.get("items", {}))
        return [_example(item_schema, components, name=name, depth=depth + 1)]
    if schema_type == "integer":
        return int(schema.get("minimum", 1))
    if schema_type == "number":
        return float(schema.get("minimum", 1))
    if schema_type == "boolean":
        return False
    if schema_type == "null":
        return None
    return _string_example(name, schema)


def _add_examples(contract: dict[str, Any]) -> None:
    components = cast(dict[str, Any], cast(dict[str, Any], contract["components"])["schemas"])
    for path_item in cast(dict[str, dict[str, Any]], contract["paths"]).values():
        for method, operation in path_item.items():
            if method not in {"get", "post", "put", "patch", "delete"}:
                continue
            request_body = cast(dict[str, Any], operation.get("requestBody", {}))
            for media in cast(dict[str, dict[str, Any]], request_body.get("content", {})).values():
                schema = cast(dict[str, Any], media.get("schema", {}))
                media.setdefault("example", _example(schema, components))
            for status_code, response in cast(
                dict[str, dict[str, Any]], operation["responses"]
            ).items():
                for media in cast(dict[str, dict[str, Any]], response.get("content", {})).values():
                    schema = cast(dict[str, Any], media.get("schema", {}))
                    if schema.get("$ref") == "#/components/schemas/ErrorEnvelope":
                        code = ERROR_CODE_EXAMPLES.get(status_code, "request_failed")
                        media.setdefault(
                            "example",
                            {
                                "error": {
                                    "code": code,
                                    "message": str(response.get("description", "Request failed")),
                                    "request_id": UUID_EXAMPLE,
                                }
                            },
                        )
                    else:
                        media.setdefault("example", _example(schema, components))


def _add_request_body_limit_responses(contract: dict[str, Any]) -> None:
    response = {
        "description": "Request body exceeds the configured global limit",
        "content": {
            "application/json": {
                "schema": {"$ref": "#/components/schemas/ErrorEnvelope"},
                "example": {
                    "error": {
                        "code": "request_too_large",
                        "message": "Request body is too large",
                        "request_id": UUID_EXAMPLE,
                    }
                },
            }
        },
    }
    for path_item in cast(dict[str, dict[str, Any]], contract["paths"]).values():
        for method, operation in path_item.items():
            if method in {"post", "put", "patch"} and operation.get("requestBody"):
                cast(dict[str, Any], operation["responses"]).setdefault("413", deepcopy(response))


def build_contract() -> dict[str, Any]:
    generated = cast(dict[str, Any], create_app(Settings(environment="test")).openapi())
    generated["info"] = {
        **cast(dict[str, Any], generated["info"]),
        "version": "0.8.0",
        "description": "Versioned REST contract for the OrbitChat desktop MVP.",
    }
    generated["servers"] = [{"url": "/api/v1", "description": "Same-origin API"}]
    generated["paths"] = {
        path.removeprefix("/api/v1"): path_item
        for path, path_item in cast(dict[str, Any], generated["paths"]).items()
        if path.startswith("/api/v1/")
    }
    components = cast(dict[str, Any], generated.setdefault("components", {}))
    security_schemes = cast(dict[str, Any], components.setdefault("securitySchemes", {}))
    security_schemes["refreshCookie"] = {
        "type": "apiKey",
        "in": "cookie",
        "name": "__Host-orbitchat_refresh",
        "description": "Rotating opaque HttpOnly cookie; local development omits __Host-.",
    }
    _add_request_body_limit_responses(generated)
    _add_examples(generated)
    return generated


def main() -> None:
    parser = argparse.ArgumentParser(description="Export the canonical OrbitChat OpenAPI contract")
    parser.add_argument(
        "--output",
        type=Path,
        default=Path(__file__).resolve().parents[2] / "contracts" / "openapi.yaml",
    )
    args = parser.parse_args()
    contract = build_contract()
    args.output.write_text(
        yaml.safe_dump(contract, sort_keys=False, allow_unicode=True, width=100),
        encoding="utf-8",
    )


if __name__ == "__main__":
    main()
