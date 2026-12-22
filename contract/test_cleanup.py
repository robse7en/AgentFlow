"""The suite cleans up after itself: backends exit when asked, and a killed run is cleared by the next.

Zellij sessions outlive the process that made them, so a leak here stays until the machine restarts.
"""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

import pytest

from support import OWNER_FILE, TEMP_PREFIX, clear_dead_runs, end_zellij_session, new_key, wait_for

needs_zellij = pytest.mark.skipif(shutil.which("zellij") is None, reason="zellij is not installed")


def _session_exists(key: str) -> bool:
    listing = subprocess.run(["zellij", "list-sessions", "--short"], capture_output=True, text=True, timeout=30).stdout
    return f"agentflow-{key}" in listing.split()


@pytest.fixture
def leftover_run(tmp_path):
    """A run directory as a test run leaves it: its owner's PID and a task with a live session."""
    key = new_key("CL")

    def make(owner: int | None) -> tuple[Path, str]:
        run = tmp_path / f"{TEMP_PREFIX}python-test"
        (run / "home" / "tasks" / key).mkdir(parents=True)
        if owner is not None:
            (run / OWNER_FILE).write_text(str(owner), encoding="utf-8")
        env = {k: v for k, v in os.environ.items() if not k.startswith("ZELLIJ")}
        # On Windows the session's shell exits at once if its input is redirected, so give it a hidden console.
        stdio = {"creationflags": subprocess.CREATE_NO_WINDOW} if sys.platform == "win32" else {
            "stdin": subprocess.DEVNULL, "stdout": subprocess.DEVNULL, "stderr": subprocess.DEVNULL}
        subprocess.run(["zellij", "attach", "--create-background", f"agentflow-{key}"], env=env, timeout=30, **stdio)
        wait_for(lambda: _session_exists(key), 15, "the zellij session")
        return run, key

    yield make
    end_zellij_session(key)


def _dead_pid() -> int:
    process = subprocess.Popen([sys.executable, "-c", ""])
    process.wait()
    return process.pid


@needs_zellij
def test_a_killed_run_is_cleared_with_its_sessions(leftover_run, tmp_path):
    run, key = leftover_run(_dead_pid())
    assert clear_dead_runs(tmp_path) == [run]
    assert not _session_exists(key)
    assert not run.exists()


@needs_zellij
@pytest.mark.parametrize("owner", [os.getpid(), None], ids=["still running", "kept with CONTRACT_KEEP"])
def test_a_live_or_kept_run_is_left_alone(leftover_run, tmp_path, owner):
    run, key = leftover_run(owner)
    assert clear_dead_runs(tmp_path) == []
    assert _session_exists(key)
    assert run.exists()


@pytest.mark.skipif(sys.platform != "win32", reason="Ctrl+Break is only sent on Windows")
def test_a_backend_shuts_down_when_asked(launch):
    """Not a hard kill: that skips the backend's own cleanup and can leave a console host spinning."""
    with launch(STUB_MANUAL="1") as backend:
        backend.stop()
        log = "".join(p.read_text(encoding="utf-8") for p in (backend.tmp / "home").rglob("*.jsonl"))
    events = [json.loads(line).get("event") for line in log.splitlines()]
    assert "application.stopped" in events, events[-5:]
