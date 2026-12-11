from __future__ import annotations

import json
import re
from pathlib import Path
from typing import Any, cast

import yaml
from jsonschema import Draft202012Validator
from openapi_spec_validator import validate

from orbitchat.app import create_app
from orbitchat.config import Settings
from orbitchat.core.ids import uuid7
from scripts.export_openapi import build_contract

ROOT = Path(__file__).resolve().parents[3]
OPENAPI_PATH = ROOT / "contracts" / "openapi.yaml"
EVENT_SCHEMA_PATH = ROOT / "contracts" / "realtime" / "event-envelope.schema.json"
COMMAND_SCHEMA_PATH = ROOT / "contracts" / "realtime" / "client-command.schema.json"
REALTIME_ERROR_SCHEMA_PATH = ROOT / "contracts" / "realtime" / "error.schema.json"
PERMISSIONS_PATH = ROOT / "contracts" / "permissions.json"
HTTP_METHODS = {"get", "post", "put", "patch", "delete"}


def _source_contract() -> dict[str, Any]:
    return cast(dict[str, Any], yaml.safe_load(OPENAPI_PATH.read_text(encoding="utf-8")))


def test_source_openapi_is_valid_and_matches_implemented_routes() -> None:
    source = OPENAPI_PATH.read_text(encoding="utf-8")
    assert re.search(r"(?:^|\s)[&*][A-Za-z0-9_-]+", source, re.MULTILINE) is None
    contract = _source_contract()
    validate(contract)
    assert contract == build_contract()
    source_operations = {
        (f"/api/v1{path}", method)
        for path, path_item in cast(dict[str, dict[str, Any]], contract["paths"]).items()
        for method in path_item
        if method in HTTP_METHODS
    }
    generated = create_app(Settings(environment="test")).openapi()
    implementation_operations = {
        (path, method)
        for path, path_item in cast(dict[str, dict[str, Any]], generated["paths"]).items()
        for method in path_item
        if method in HTTP_METHODS
    }
    assert source_operations == implementation_operations


def test_playback_range_contract_is_usable_without_out_of_band_headers() -> None:
    operation = _source_contract()["paths"]["/uploads/{upload_id}/playback/content"]["get"]
    headers = {
        parameter["name"].lower(): parameter
        for parameter in operation["parameters"]
        if parameter["in"] == "header"
    }
    assert headers["range"]["required"] is True
    assert headers["range"]["schema"]["type"] == "string"
    assert headers["if-range"].get("required", False) is False
    assert headers["if-range"]["schema"]["type"] == "string"

    responses = operation["responses"]
    assert {status for status in responses if status.startswith("2")} == {"206"}
    assert {"412", "416", "422"} <= responses.keys()
    response = responses["206"]
    assert response["content"]["application/octet-stream"]["schema"] == {
        "type": "string",
        "format": "binary",
    }
    for header in ("Content-Range", "ETag", "X-Block-SHA256"):
        assert response["headers"][header]["schema"]["type"] == "string"
        assert response["headers"][header]["required"] is True
    assert responses["416"]["headers"]["Content-Range"]["required"] is True


def test_operation_ids_are_unique_and_secrets_are_not_response_fields() -> None:
    contract = _source_contract()
    operations = [
        operation
        for path_item in cast(dict[str, dict[str, Any]], contract["paths"]).values()
        for method, operation in path_item.items()
        if method in HTTP_METHODS
    ]
    operation_ids = [str(operation["operationId"]) for operation in operations]
    assert len(operation_ids) == len(set(operation_ids))
    serialized_schemas = json.dumps(contract["components"]["schemas"])
    assert "password_hash" not in serialized_schemas
    assert "refresh_token" not in serialized_schemas


def test_shared_role_permission_contract_matches_backend_bits() -> None:
    from orbitchat.db.models import ALL_PERMISSIONS, Permission

    registry = json.loads(PERMISSIONS_PATH.read_text(encoding="utf-8"))["permissions"]
    contract_bits = {permission["key"]: permission["bit"] for permission in registry}
    backend_bits = {permission.name: int(permission) for permission in Permission}
    assert contract_bits == backend_bits
    assert len({permission["bit"] for permission in registry}) == len(registry)
    assert sum(permission["bit"] for permission in registry) == ALL_PERMISSIONS


def test_json_requests_and_responses_have_examples_and_security_schemes() -> None:
    contract = _source_contract()
    components = cast(dict[str, Any], contract["components"])
    security_schemes = cast(dict[str, Any], components["securitySchemes"])
    assert security_schemes["bearerAuth"]["type"] == "http"
    assert security_schemes["refreshCookie"]["in"] == "cookie"
    for path_item in cast(dict[str, dict[str, Any]], contract["paths"]).values():
        for method, operation in path_item.items():
            if method not in HTTP_METHODS:
                continue
            request_content = cast(
                dict[str, dict[str, Any]],
                cast(dict[str, Any], operation.get("requestBody", {})).get("content", {}),
            )
            for media in request_content.values():
                assert "example" in media
            for response in cast(dict[str, dict[str, Any]], operation["responses"]).values():
                response_content = cast(dict[str, dict[str, Any]], response.get("content", {}))
                for media in response_content.values():
                    assert "example" in media
            if method in {"post", "put", "patch"} and operation.get("requestBody"):
                too_large = cast(dict[str, Any], operation["responses"]["413"])
                example = too_large["content"]["application/json"]["example"]
                assert example["error"]["code"] == "request_too_large"


def test_realtime_envelope_schema_accepts_valid_event_and_rejects_unknown_fields() -> None:
    schema = json.loads(EVENT_SCHEMA_PATH.read_text(encoding="utf-8"))
    Draft202012Validator.check_schema(schema)
    event = {
        "version": 1,
        "event_id": str(uuid7()),
        "type": "connection.ready",
        "sequence": 0,
        "occurred_at": "2026-07-13T10:00:00Z",
        "data": {},
    }
    Draft202012Validator(schema, format_checker=Draft202012Validator.FORMAT_CHECKER).validate(event)
    event["unexpected"] = True
    errors = list(Draft202012Validator(schema).iter_errors(event))
    assert errors


def test_realtime_command_and_error_schemas_enforce_protocol_shapes() -> None:
    command_schema = json.loads(COMMAND_SCHEMA_PATH.read_text(encoding="utf-8"))
    error_schema = json.loads(REALTIME_ERROR_SCHEMA_PATH.read_text(encoding="utf-8"))
    Draft202012Validator.check_schema(command_schema)
    Draft202012Validator.check_schema(error_schema)
    validator = Draft202012Validator(
        command_schema, format_checker=Draft202012Validator.FORMAT_CHECKER
    )
    validator.validate({"op": "ack", "sequence": 42, "request_id": "request-42"})
    validator.validate({"op": "typing.start", "channel_id": str(uuid7())})
    assert list(validator.iter_errors({"op": "ack"}))
    assert list(
        validator.iter_errors(
            {
                "op": "typing.start",
                "channel_id": str(uuid7()),
                "conversation_id": str(uuid7()),
            }
        )
    )
    Draft202012Validator(error_schema).validate(
        {
            "version": 1,
            "code": "invalid_ack",
            "message": "Cannot acknowledge an unseen sequence",
            "request_id": str(uuid7()),
        }
    )
