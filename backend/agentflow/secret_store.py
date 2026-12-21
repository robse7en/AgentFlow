"""The Jira API token's place outside config.json: Windows Credential Manager.

The Rust backend (app/crates/core/src/secrets.rs) reads and writes the same entries, so the entry
name, the user name and the blob encoding here are a contract between the two backends (checked by
contract/test_jira_settings.py):

- one generic credential per config.json, named by `jira_entry`;
- its user name is the origin of the Jira site the token belongs to, and the token is used only for
  that origin, so changing `jira.baseUrl` never sends a saved token to another host;
- its blob is the token in UTF-8.
"""

from __future__ import annotations

import sys
from dataclasses import dataclass, field
from pathlib import Path
from typing import Protocol

import httpx


class SecretError(Exception):
    """The credential store could not be read or written."""


@dataclass(frozen=True)
class Credential:
    """A saved token and the Jira site (as `site_origin` gives it) it may be sent to."""
    site: str
    token: str = field(repr=False)


class SecretStore(Protocol):
    available: bool  # False: this system has no store, and the token stays in config.json

    def load(self, entry: str) -> Credential | None: ...
    def save(self, entry: str, credential: Credential) -> None: ...
    def delete(self, entry: str) -> None: ...  # an entry that does not exist is fine


def jira_entry(config_file: Path) -> str:
    """The entry holding the Jira token of the instance configured by `config_file`."""
    path = str(config_file.resolve())
    if sys.platform == "win32":
        # The desktop app saves verbatim (\\?\) paths, which resolve() keeps.
        if path.startswith("\\\\?\\UNC\\"):
            path = "\\\\" + path[8:]
        path = path.removeprefix("\\\\?\\").lower()
    return f"AgentFlow/Jira/{path}"


def site_origin(base_url: str | None) -> str | None:
    """https://host[:port] of a Jira base URL, or None when it is not a usable URL."""
    try:
        url = httpx.URL((base_url or "").strip())
    except (httpx.InvalidURL, ValueError):
        return None
    if not url.scheme or not url.host:
        return None
    host = url.raw_host.decode("ascii").lower()
    host = f"[{host}]" if ":" in host else host
    return f"{url.scheme}://{host}" + (f":{url.port}" if url.port else "")


def saved_token(store: SecretStore, config_file: Path, base_url: str | None) -> str | None:
    """The saved token for `config_file`, when it belongs to the site at `base_url`."""
    site = site_origin(base_url)
    saved = store.load(jira_entry(config_file)) if site else None
    return saved.token or None if saved and saved.site == site else None


class NoSecretStore:
    """For systems without a credential store AgentFlow can use."""
    available = False

    def load(self, entry: str) -> Credential | None:
        return None

    def save(self, entry: str, credential: Credential) -> None:
        raise SecretError("This system has no credential store AgentFlow can use")

    def delete(self, entry: str) -> None:
        pass


def default() -> SecretStore:
    """The credential store of this operating system."""
    return CredentialManager() if sys.platform == "win32" else NoSecretStore()


if sys.platform == "win32":
    import ctypes
    from ctypes import wintypes

    _GENERIC = 1
    _PERSIST_LOCAL_MACHINE = 2
    _NOT_FOUND = 1168

    class _CREDENTIALW(ctypes.Structure):
        _fields_ = [
            ("Flags", wintypes.DWORD), ("Type", wintypes.DWORD), ("TargetName", wintypes.LPWSTR),
            ("Comment", wintypes.LPWSTR), ("LastWritten", wintypes.FILETIME),
            ("CredentialBlobSize", wintypes.DWORD), ("CredentialBlob", ctypes.POINTER(ctypes.c_ubyte)),
            ("Persist", wintypes.DWORD), ("AttributeCount", wintypes.DWORD), ("Attributes", ctypes.c_void_p),
            ("TargetAlias", wintypes.LPWSTR), ("UserName", wintypes.LPWSTR),
        ]

    _api = ctypes.WinDLL("advapi32", use_last_error=True)
    _api.CredReadW.argtypes = [wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD,
                               ctypes.POINTER(ctypes.POINTER(_CREDENTIALW))]
    _api.CredWriteW.argtypes = [ctypes.POINTER(_CREDENTIALW), wintypes.DWORD]
    _api.CredDeleteW.argtypes = [wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD]
    _api.CredFree.argtypes = [ctypes.c_void_p]
    _api.CredFree.restype = None

    def _failure(action: str) -> SecretError:
        reason = ctypes.FormatError(ctypes.get_last_error()).strip()
        return SecretError(f"Could not {action} the Jira token in Windows Credential Manager: {reason}")

    class CredentialManager:
        available = True

        def load(self, entry: str) -> Credential | None:
            found = ctypes.POINTER(_CREDENTIALW)()
            if not _api.CredReadW(entry, _GENERIC, 0, ctypes.byref(found)):
                if ctypes.get_last_error() == _NOT_FOUND:
                    return None
                raise _failure("read")
            try:
                record = found.contents
                token = ctypes.string_at(record.CredentialBlob, record.CredentialBlobSize).decode("utf-8")
                return Credential(record.UserName or "", token)
            except UnicodeDecodeError:
                raise SecretError("The Jira token in Windows Credential Manager is unreadable") from None
            finally:
                _api.CredFree(found)

        def save(self, entry: str, credential: Credential) -> None:
            blob = credential.token.encode("utf-8")
            record = _CREDENTIALW(
                Type=_GENERIC, TargetName=entry, UserName=credential.site, Persist=_PERSIST_LOCAL_MACHINE,
                CredentialBlobSize=len(blob), CredentialBlob=(ctypes.c_ubyte * len(blob)).from_buffer_copy(blob))
            if not _api.CredWriteW(ctypes.byref(record), 0):
                raise _failure("save")

        def delete(self, entry: str) -> None:
            if not _api.CredDeleteW(entry, _GENERIC, 0) and ctypes.get_last_error() != _NOT_FOUND:
                raise _failure("delete")
