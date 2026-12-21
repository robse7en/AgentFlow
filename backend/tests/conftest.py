"""Shared fixtures."""

import pytest

from agentflow import secret_store


class MemorySecrets:
    """A credential store that only lives as long as the test."""
    available = True

    def __init__(self):
        self.entries: dict[str, secret_store.Credential] = {}

    def load(self, entry):
        return self.entries.get(entry)

    def save(self, entry, credential):
        self.entries[entry] = credential

    def delete(self, entry):
        self.entries.pop(entry, None)


@pytest.fixture(autouse=True)
def secrets(monkeypatch):
    """No test may read or write the user's real credential store."""
    store = MemorySecrets()
    monkeypatch.setattr(secret_store, "default", lambda: store)
    return store
