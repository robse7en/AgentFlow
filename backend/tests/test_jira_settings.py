"""The Settings page's Jira panel: the token leaves config.json for the credential store, is never
returned, and is never used with a site other than the one it was saved for."""

import asyncio
import json
import sys
import uuid
from types import SimpleNamespace

import httpx
import pytest
from fastapi import HTTPException

from agentflow import secret_store
from agentflow.api import jira_settings
from agentflow.api.config import system_info
from agentflow.api.deps import AppState
from agentflow.api.jira_settings import Connection, JiraSettings, save_jira_settings, test_jira_connection as try_connection
from agentflow.config import jira_startup_problem, read_config
from agentflow.secret_store import Credential, NoSecretStore, SecretError, jira_entry, site_origin
from agentflow.services.jira_client import JiraService

SITE = "https://x.atlassian.net"
CREDENTIAL_MANAGER = secret_store.CredentialManager if sys.platform == "win32" else None


def make_state(tmp_path, secrets, jira=None) -> AppState:
    config_file = tmp_path / "config.json"
    config_file.write_text(json.dumps({"workflow": {"maxReviewIterations": 4}, **({"jira": jira} if jira else {})}),
                           encoding="utf-8")
    return AppState(config=read_config(config_file, secrets), config_file=config_file, db=None, git=None,
                    zellij=None, harnesses=SimpleNamespace(capabilities={}), broadcaster=None,
                    engine=SimpleNamespace(_launch_lock=asyncio.Lock()), system={}, secrets=secrets)


def form(**changes) -> JiraSettings:
    return JiraSettings.model_validate({
        "enabled": True, "baseUrl": SITE, "email": "a@b.com", "apiToken": None,
        "autoTransitionStatus": None, "autoTransitionFromStatuses": ["To Do"],
        "prCreatedTransitionStatus": "In Code Review", "prCreatedTransitionFromStatuses": ["*"], **changes})


def on_disk(state) -> dict:
    return json.loads(state.config_file.read_text(encoding="utf-8"))


async def test_a_new_token_goes_to_the_store_and_never_to_the_file_or_the_response(tmp_path, secrets):
    state = make_state(tmp_path, secrets)
    result = await save_jira_settings(form(baseUrl=f" {SITE}/ ", apiToken=" secret-token "), state)
    assert secrets.entries == {jira_entry(state.config_file): Credential(SITE, "secret-token")}
    assert "secret-token" not in state.config_file.read_text(encoding="utf-8")
    assert "secret-token" not in json.dumps(result)
    assert result["jiraEnabled"] and result["jira"]["tokenLocation"] == "credentialStore"
    assert on_disk(state)["jira"]["baseUrl"] == SITE
    assert on_disk(state)["workflow"] == {"maxReviewIterations": 4}
    # Live at once, and after a restart.
    assert state.config.jira.token == "secret-token"
    restarted = read_config(state.config_file, secrets)
    assert restarted.jira.token == "secret-token" and jira_startup_problem(restarted) is None
    assert "secret-token" not in restarted.to_json()


async def test_saving_moves_a_token_out_of_the_file(tmp_path, secrets):
    state = make_state(tmp_path, secrets, {"enabled": True, "base_url": SITE, "email": "a@b.com", "api_token": "old"})
    assert system_info(state)["jira"]["tokenLocation"] == "configFile"
    await save_jira_settings(form(), state)
    jira = on_disk(state)["jira"]
    assert jira["apiToken"] is None and not {"api_token", "base_url"} & set(jira)
    assert secrets.entries[jira_entry(state.config_file)] == Credential(SITE, "old")


async def test_saving_keeps_the_autopilot_rules_written_by_hand(tmp_path, secrets):
    autopilot = {"skipLabel": "mine", "rules": [{"epic": "Billing", "projects": ["billing"]}]}
    state = make_state(tmp_path, secrets, {"enabled": True, "baseUrl": SITE, "apiToken": "old", "autopilot": autopilot})
    await save_jira_settings(form(), state)
    assert on_disk(state)["jira"]["autopilot"] == autopilot


async def test_a_token_written_by_hand_is_used_before_the_stored_one(tmp_path, secrets):
    secrets.save(jira_entry(tmp_path / "config.json"), Credential(SITE, "stored"))
    state = make_state(tmp_path, secrets, {"enabled": True, "baseUrl": SITE, "apiToken": "by-hand"})
    assert state.config.jira.token == "by-hand"


@pytest.mark.parametrize("where", ["file", "store"])
async def test_the_saved_token_is_never_used_with_another_site(tmp_path, secrets, where, monkeypatch):
    state = make_state(tmp_path, secrets, {"enabled": True, "baseUrl": SITE, "apiToken": "saved"})
    if where == "store":
        await save_jira_settings(form(), state)
    before, entries = state.config_file.read_bytes(), dict(secrets.entries)
    monkeypatch.setattr(JiraService, "fetch_myself", lambda self: pytest.fail("signed in to another site"))
    for other in ("https://evil.example", f"{SITE}:8443", f"{SITE}.evil.example"):
        for request in (try_connection(Connection(baseUrl=other, email="a@b.com"), state),
                        save_jira_settings(form(baseUrl=other), state),
                        save_jira_settings(form(baseUrl=other, enabled=False), state)):
            with pytest.raises(HTTPException) as refused:
                await request
            assert refused.value.status_code == 422 and "API token" in refused.value.detail
    assert state.config_file.read_bytes() == before and secrets.entries == entries


async def test_editing_the_site_by_hand_does_not_send_it_the_stored_token(tmp_path, secrets):
    state = make_state(tmp_path, secrets)
    await save_jira_settings(form(apiToken="t"), state)
    raw = on_disk(state)
    raw["jira"]["baseUrl"] = "https://evil.example"
    state.config_file.write_text(json.dumps(raw), encoding="utf-8")
    config = read_config(state.config_file, secrets)
    assert config.jira.token is None and "jira.apiToken" in jira_startup_problem(config)


async def test_clearing_the_site_does_not_write_the_stored_token_to_the_file(tmp_path, secrets):
    state = make_state(tmp_path, secrets)
    await save_jira_settings(form(apiToken="stored-token"), state)
    await save_jira_settings(form(enabled=False, baseUrl=""), state)
    assert "stored-token" not in state.config_file.read_text(encoding="utf-8")
    assert state.config.jira.token is None


async def test_a_failed_config_write_puts_the_previous_token_back(tmp_path, secrets, monkeypatch):
    state = make_state(tmp_path, secrets)
    await save_jira_settings(form(apiToken="first"), state)

    def fail(*_args):
        raise HTTPException(500, "disk full")
    monkeypatch.setattr(jira_settings, "_save_raw", fail)
    with pytest.raises(HTTPException, match="disk full"):
        await save_jira_settings(form(apiToken="second"), state)
    assert secrets.entries[jira_entry(state.config_file)].token == "first"
    assert state.config.jira.token == "first"


async def test_a_store_that_refuses_the_token_changes_nothing(tmp_path, secrets, monkeypatch):
    state = make_state(tmp_path, secrets)
    before = state.config_file.read_bytes()

    def refuse(*_args):
        raise SecretError("store locked")
    monkeypatch.setattr(secrets, "save", refuse)
    with pytest.raises(HTTPException, match="store locked"):
        await save_jira_settings(form(apiToken="t"), state)
    assert state.config_file.read_bytes() == before and not state.config.jira.enabled


async def test_without_a_store_the_token_stays_in_the_file(tmp_path):
    state = make_state(tmp_path, NoSecretStore())
    result = await save_jira_settings(form(apiToken="t"), state)
    assert on_disk(state)["jira"]["apiToken"] == "t"
    assert result["jira"]["tokenLocation"] == "configFile" and not result["jira"]["credentialStoreAvailable"]
    await save_jira_settings(form(), state)
    assert on_disk(state)["jira"]["apiToken"] == "t"


@pytest.mark.parametrize("changes, problem", [
    ({"baseUrl": ""}, "site URL"),
    ({"apiToken": None}, "API token"),
    *[({"baseUrl": url}, "https://") for url in (
        "http://x.atlassian.net", "https://", "x.atlassian.net", "https://user:pw@x.atlassian.net", f"{SITE}?a=b",
        f"{SITE}#a", "https://good.example\\@evil.example", "https://x.atla ssian.net", "https:x.atlassian.net")],
])
async def test_incomplete_or_unsafe_settings_are_refused(tmp_path, secrets, changes, problem):
    state = make_state(tmp_path, secrets)
    before = state.config_file.read_bytes()
    with pytest.raises(HTTPException) as refused:
        await save_jira_settings(form(**{"apiToken": "t", **changes}), state)
    assert refused.value.status_code == 422 and problem in refused.value.detail
    assert state.config_file.read_bytes() == before and not secrets.entries


async def test_testing_signs_in_with_the_form_and_saves_nothing(tmp_path, secrets, monkeypatch):
    state = make_state(tmp_path, secrets)
    before = state.config_file.read_bytes()
    seen = []

    def answer(request):
        seen.append((str(request.url), request.headers["authorization"]))
        return httpx.Response(200, json={"displayName": "Ada"})
    monkeypatch.setattr(jira_settings, "JiraService", lambda config: JiraService(config, httpx.MockTransport(answer)))
    result = await try_connection(Connection(baseUrl=SITE, email="", apiToken="typed"), state)
    assert result == {"account": "Ada"}
    assert seen == [(f"{SITE}/rest/api/2/myself", "Bearer typed")]
    assert state.config_file.read_bytes() == before and not secrets.entries


def test_origins_ignore_paths_case_and_the_default_port():
    assert site_origin("https://X.Atlassian.net/jira/") == site_origin(f"{SITE}:443") == SITE
    assert site_origin("https://[::1]:8443/") == "https://[::1]:8443"
    assert site_origin("nonsense") is None and site_origin(None) is None


@pytest.mark.skipif(sys.platform != "win32", reason="Windows paths and Credential Manager")
def test_one_config_file_has_one_entry_however_its_path_is_written(tmp_path):
    from pathlib import Path
    file = tmp_path / "Config.json"
    file.write_text("{}", encoding="utf-8")
    entry = jira_entry(file)
    assert jira_entry(Path(f"\\\\?\\{file.resolve()}")) == jira_entry(Path(str(file).upper())) == entry


@pytest.mark.skipif(sys.platform != "win32", reason="Windows paths and Credential Manager")
def test_credential_manager_round_trips_replaces_and_deletes():
    store = CREDENTIAL_MANAGER()
    entry = f"AgentFlow/test/{uuid.uuid4()}"
    first, second = Credential("https://a.example", "tökén"), Credential("https://b.example", "second")
    try:
        store.save(entry, first)
        assert store.load(entry) == first
        store.save(entry, second)
        assert store.load(entry) == second
    finally:
        store.delete(entry)
    assert store.load(entry) is None
    store.delete(entry)
