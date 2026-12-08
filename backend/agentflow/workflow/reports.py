"""Problems agents report with their task or environment (`flowctl report`).

A report is a record on the task, in `<task>/reports.json`, for the human who maintains AgentFlow's
setup: a missing file, a rejected credential, a tool that fails without an error, instructions that
contradict each other. It never changes workflow state, and the agent carries on (or uses `flowctl fail`).
Report text is agent output: shown as plain text, and normalised to one line before it is written.

`validate` matches the Rust port (`app/crates/core/src/engine/reports.rs`)."""
import json
from pathlib import Path
from typing import Any

from .lessons import normalize

KINDS = ("environment", "tool", "credential", "instructions", "other")
MAX_REPORT_CHARS = 500
MAX_PER_RUN = 10
MAX_PER_TASK = 100
MAX_FILE_BYTES = 1024 * 1024
FILE = "reports.json"


class ReportError(ValueError):
    pass


def validate(kind: str, text: str) -> str:
    """The normalised report, or ReportError saying what to fix."""
    if kind not in KINDS:
        raise ReportError(f"A report's kind is one of {', '.join(KINDS)}")
    line = normalize(text)
    if not line:
        raise ReportError("A report needs text")
    if "\x00" in line:
        raise ReportError("A report cannot contain NUL characters")
    if len(line) > MAX_REPORT_CHARS:
        raise ReportError(f"A report is at most {MAX_REPORT_CHARS} characters (this one has {len(line)})")
    return line


def path(task_dir: Path) -> Path:
    return task_dir / FILE


def read(task_dir: Path) -> list[dict[str, Any]]:
    """The task's reports, oldest first. A missing file is no reports; an unreadable one fails
    closed (ReportError) rather than being replaced."""
    target = path(task_dir)
    if not target.exists():
        return []
    try:
        with target.open("rb") as stream:
            raw = stream.read(MAX_FILE_BYTES + 1)
        if len(raw) > MAX_FILE_BYTES:
            raise ReportError("The task's reports file is too large")
        data = json.loads(raw.decode("utf-8"))
        if data.get("schema") != 1 or not isinstance(data.get("reports"), list):
            raise ReportError("The task's reports file has an unknown format")
        return data["reports"]
    except (OSError, UnicodeError, ValueError, AttributeError) as exc:
        if isinstance(exc, ReportError):
            raise
        raise ReportError(f"The task's reports file is unreadable: {exc}") from exc
