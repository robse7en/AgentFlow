"""Settings > Jira: saving and testing the connection, and the credential entry both backends share.

On Windows this uses the real Credential Manager, through its own Win32 calls: each entry is written
or read here in the documented format, so a backend that drifts from it cannot read the other
backend's token. Entries are named after the backend's temporary config.json and removed again."""

from __future__ import annotations

import ctypes
import json
import sys
from contextlib import contextmanager

import httpx
import pytest

from test_jira import jira_server

windows = pytest.mark.skipif(sys.platform != "win32", reason="Windows Credential Manager")

if sys.platform == "win32":
    from ctypes import wintypes

    class CREDENTIAL(ctypes.Structure):
        _fields_ = [("Flags", wintypes.DWORD), ("Type", wintypes.DWORD), ("TargetName", wintypes.LPWSTR),
                    ("Comment", wintypes.LPWSTR), ("LastWritten", wintypes.FILETIME),
                    ("BlobSize", wintypes.DWORD), ("Blob", ctypes.c_void_p), ("Persist", wintypes.DWORD),
                    ("AttributeCount", wintypes.DWORD), ("Attributes", ctypes.c_void_p),
                    ("TargetAlias", wintypes.LPWSTR), ("UserName", wintypes.LPWSTR)]

    advapi = ctypes.WinDLL("advapi32", use_last_error=True)
    advapi.CredFree.argtypes = [ctypes.c_void_p]


def entry(backend) -> str:
    return f"AgentFlow/Jira/{str(backend.config_file.resolve()).lower()}"


def read_entry(name: str) -> tuple[str, str] | None:
    found = ctypes.POINTER(CREDENTIAL)()
    if not advapi.CredReadW(name, 1, 0, ctypes.byref(found)):
        assert ctypes.get_last_error() == 1168
        return None
    try:
        return found.contents.UserName, ctypes.string_at(found.contents.Blob, found.contents.BlobSize).decode()
    finally:
        advapi.CredFree(found)


def write_entry(name: str, site: str, token: str) -> None:
    blob = ctypes.create_string_buffer(token.encode(), len(token.encode()))
    record = CREDENTIAL(Type=1, TargetName=name, UserName=site, Persist=2, BlobSize=len(blob),
                        Blob=ctypes.cast(blob, ctypes.c_void_p))
    assert advapi.CredWriteW(ctypes.byref(record), 0), ctypes.FormatError(ctypes.get_last_error())


@contextmanager
def removing_entry(backend):
    try:
        yield
    finally:
        if sys.platform == "win32":
            advapi.CredDeleteW(entry(backend), 1, 0)


def form(site: str, **changes) -> dict:
    return {"enabled": True, "baseUrl": site, "email": "fixture@example.test", "apiToken": None,
            "autoTransitionStatus": None, "autoTransitionFromStatuses": ["To Do"],
            "prCreatedTransitionStatus": "In Code Review", "prCreatedTransitionFromStatuses": ["*"], **changes}


@windows
def test_a_connection_is_tested_saved_outside_the_file_and_used(launch, tmp_path, monkeypatch):
    with jira_server(tmp_path) as (base, requests, ca):
        monkeypatch.setenv("SSL_CERT_FILE", str(ca))
        with launch() as backend, removing_entry(backend):
            human = backend.human()
            assert human.ok("GET", "/api/config")["jira"]["tokenLocation"] is None
            typed = {"baseUrl": base + "/", "email": "fixture@example.test", "apiToken": "typed-token"}
            assert "account" in human.ok("POST", "/api/config/jira/test", json=typed)
            assert requests[-1][0] == "/rest/api/3/myself" and requests[-1][1].startswith("Basic ")
            assert read_entry(entry(backend)) is None, "testing saves nothing"

            saved = human.ok("PUT", "/api/config/jira", json=form(base + "/", apiToken="typed-token"))
            assert saved["jira"]["tokenLocation"] == "credentialStore" and saved["jiraEnabled"] is True
            assert "typed-token" not in json.dumps(saved)
            assert "typed-token" not in backend.config_file.read_text(encoding="utf-8")
            assert read_entry(entry(backend)) == (base, "typed-token")
            assert human.ok("GET", "/api/jira/search?query=DE")[0]["key"] == "DE-1", "live without a restart"

            # Another host never gets the saved token.
            for method, path, body in (("POST", "/api/config/jira/test", {**typed, "apiToken": None}),
                                       ("PUT", "/api/config/jira", form(base))):
                refused = human.client.request(method, path, json={**body, "baseUrl": "https://localhost:1"})
                assert refused.status_code == 422 and "API token" in refused.json()["detail"]
            assert "typed-token" not in human.get("/api/diagnostics").text
            assert "typed-token" not in backend.log_tail(1000)


@windows
def test_an_entry_written_by_the_other_backend_is_used_after_a_reload(launch, tmp_path):
    site = "https://jira.example.test"
    with launch() as backend, removing_entry(backend):
        human = backend.human()
        write_entry(entry(backend), site, "from-elsewhere")
        raw = json.loads(backend.config_file.read_text(encoding="utf-8"))
        raw["jira"] = {"enabled": True, "baseUrl": site + "/", "email": "a@b.c"}
        backend.config_file.write_text(json.dumps(raw), encoding="utf-8")
        config = human.ok("POST", "/api/config/reload")
        assert config["jiraEnabled"] is True and config["jira"]["tokenLocation"] == "credentialStore"
        # Saved for one site, so not used for another.
        raw["jira"]["baseUrl"] = "https://other.example.test"
        backend.config_file.write_text(json.dumps(raw), encoding="utf-8")
        assert human.ok("POST", "/api/config/reload")["jira"]["tokenLocation"] is None


def test_only_the_human_can_change_or_test_the_connection(launch):
    with launch() as backend:
        human = backend.human()
        before = backend.config_file.read_bytes()
        agent = {"Authorization": "Bearer secret"}
        for method, path in (("PUT", "/api/config/jira"), ("POST", "/api/config/jira/test")):
            body = form("https://jira.example.test", apiToken="t")
            url = backend.url + path
            assert httpx.request(method, url, json=body, headers=agent).status_code == 403
            assert httpx.request(method, url, json=body).status_code == 401
            foreign = human.client.request(method, path, json=body, headers={"Origin": "http://evil.test"})
            assert foreign.status_code == 403
        assert backend.config_file.read_bytes() == before
