"""Evidence for a listener's replies and the launch state shown by the desktop."""

import pytest

from chat_member import in_launch_state, is_turn, replies


@pytest.mark.parametrize("state", ["waiting", "listening", "exited", "failed", "interrupted"])
def test_desktop_state_requires_the_matching_membership(state):
    left = "2026-12-20T12:00:00Z"
    member = {"launch_state": state, "left_at": None if state in {"waiting", "listening"} else left}
    assert in_launch_state(member, {state})
    assert not in_launch_state(member | {"left_at": None if member["left_at"] else left}, {state})
    assert not in_launch_state({"left_at": member["left_at"]}, {state})
    assert not in_launch_state(member | {"launch_state": "idle"}, {state})


@pytest.mark.parametrize("change", [
    {"actor": {"member_id": "other"}},
    {"recipient_ids": []},
    {"recipient_ids": ["other"]},
    {"recipient_ids": ["host", "other"]},
    {"event_id": "10"},
    {"event_id": "9"},
    {"kind": "signal"},
    {"payload": {"text": "MOCK-ANSWER 1"}},
])
def test_only_new_replies_from_the_listener_to_the_host_count(change):
    sent = {"kind": "message", "event_id": "11", "actor": {"member_id": "agent"},
            "recipient_ids": ["host"], "payload": {"text": "@pm MOCK-ANSWER 2"}}
    assert replies([sent | change, sent], "agent", "host", "10") == ["11"]


@pytest.mark.parametrize("path", ["/v1/messages", "/responses", "/v1/chat/completions"])
def test_only_model_turns_are_delivery_evidence(path):
    request = {"path": path, "method": "POST", "body": {"tools": [{"name": "chat_send"}]}}
    assert is_turn(request)
    assert not is_turn(request | {"path": "/v1/messages/count_tokens"})
    assert not is_turn(request | {"method": "GET"})
    assert not is_turn(request | {"body": {}})
