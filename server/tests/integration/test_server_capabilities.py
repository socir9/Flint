import pytest
from fastapi.testclient import TestClient

from tests.helpers import authorization
from tests.integration.test_communities_api import _account, _server

pytestmark = pytest.mark.integration


def test_capabilities_match_enforced_permissions(api_client: TestClient) -> None:
    owner, _ = _account(api_client, "cap_owner")
    member, _ = _account(api_client, "cap_member")
    server = _server(api_client, owner)
    base = f"/api/v1/servers/{server['id']}"
    owner_headers, member_headers = authorization(owner), authorization(member)
    assert api_client.get(base + "/capabilities").status_code == 401
    assert api_client.get(base + "/capabilities", headers=member_headers).status_code in (403, 404)
    assert api_client.get(base + "/capabilities", headers=owner_headers).json() == {
        "create_invites": True,
        "manage_channels": True,
        "manage_invites": True,
        "manage_messages": True,
        "kick_members": True,
        "ban_members": True,
        "moderate_members": True,
        "timeout_until": None,
    }
    invite = api_client.post(base + "/invites", headers=owner_headers, json={}).json()
    assert (
        api_client.post(
            f"/api/v1/invites/{invite['code']}/join", headers=member_headers
        ).status_code
        == 200
    )
    assert api_client.get(base + "/capabilities", headers=member_headers).json() == {
        "create_invites": True,
        "manage_channels": False,
        "manage_invites": False,
        "manage_messages": False,
        "kick_members": False,
        "ban_members": False,
        "moderate_members": False,
        "timeout_until": None,
    }
    for kind in ("text", "voice"):
        assert (
            api_client.post(
                base + "/channels", headers=member_headers, json={"type": kind, "name": kind}
            ).status_code
            == 403
        )
        assert (
            api_client.post(
                base + "/channels", headers=owner_headers, json={"type": kind, "name": kind}
            ).status_code
            == 201
        )
    assert (
        api_client.delete(f"/api/v1/invites/{invite['id']}", headers=member_headers).status_code
        == 403
    )
    assert (
        api_client.delete(f"/api/v1/invites/{invite['id']}", headers=owner_headers).status_code
        == 204
    )
    assert (
        api_client.post(
            f"/api/v1/invites/{invite['code']}/join", headers=member_headers
        ).status_code
        == 404
    )
