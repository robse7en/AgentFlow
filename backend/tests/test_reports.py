"""Agent problem reports (`flowctl report`): a record for whoever maintains the setup. A report must
never change the run or the workflow, because agents are told to report problems they worked around too."""

import json
from pathlib import Path

import pytest

from agentflow.workflow import default_workflow as wf
from agentflow.workflow import instructions, prompts, reports
from agentflow.workflow.engine import WorkflowError
from test_retry_briefing import HEADING, failed_attempt, launching, prompt_of_latest_run  # noqa: F401 - fixture
from test_workflow_safety import add_run, engine, task_state  # noqa: F401 - fixture


def test_a_report_is_one_trimmed_line_of_a_known_kind():
    assert reports.validate("tool", "  dotnet test\n\n hung   silently ") == "dotnet test hung silently"
    with pytest.raises(reports.ReportError, match="kind is one of environment, tool, credential, instructions, other"):
        reports.validate("disk", "Out of space")
    with pytest.raises(reports.ReportError, match="needs text"):
        reports.validate("other", " \n\t ")
    with pytest.raises(reports.ReportError, match="at most 500 characters"):
        reports.validate("other", "x" * 501)
    assert reports.validate("other", "é" * 500) == "é" * 500
    with pytest.raises(reports.ReportError, match="NUL"):
        reports.validate("other", "a\x00b")


@pytest.mark.asyncio
async def test_a_report_is_recorded_without_touching_the_run(engine):
    run_id = add_run(engine, wf.IMPLEMENTER)
    result = await engine.agent_report("TEST-1", "implementer", run_id, "credential", "JIRA_TOKEN\nrejected (401)")
    assert result["ok"] and result["count"] == 1
    snapshot = engine.snapshot("TEST-1")
    [report] = snapshot["reports"]
    assert (report["role"], report["nodeKey"], report["runId"], report["kind"], report["text"]) == (
        "implementer", wf.IMPLEMENTER, run_id, "credential", "JIRA_TOKEN rejected (401)")
    # The agent keeps working: a report that stopped or failed the node would punish honest reporting.
    assert task_state(engine, wf.IMPLEMENTER) == "RUNNING"
    assert any(event["message"] == "Implementer reported a problem (credential)" for event in snapshot["events"])


@pytest.mark.asyncio
async def test_reports_need_an_active_run_a_known_kind_and_are_capped(engine):
    with pytest.raises(WorkflowError, match="active run") as error:
        await engine.agent_report("TEST-1", "implementer", add_run(engine, wf.IMPLEMENTER, "COMPLETED"), "tool", "Late")
    assert error.value.status_code == 409
    run_id = add_run(engine, wf.IMPLEMENTER)
    with pytest.raises(WorkflowError) as error:
        await engine.agent_report("TEST-1", "implementer", run_id, "disk", "Out of space")
    assert error.value.status_code == 422
    for n in range(reports.MAX_PER_RUN):
        await engine.agent_report("TEST-1", "implementer", run_id, "tool", f"Report {n}")
    with pytest.raises(WorkflowError, match="already sent 10 reports"):
        await engine.agent_report("TEST-1", "implementer", run_id, "tool", "One too many")


@pytest.mark.asyncio
async def test_an_unreadable_reports_file_fails_closed(engine):
    await engine.agent_report("TEST-1", "implementer", add_run(engine, wf.IMPLEMENTER), "tool", "First")
    store = reports.path(Path(engine.snapshot("TEST-1")["taskDir"]))
    store.write_text("{not json", encoding="utf-8")
    with pytest.raises(WorkflowError, match="unreadable") as error:
        await engine.agent_report("TEST-1", "implementer", add_run(engine, wf.IMPLEMENTER), "tool", "Second")
    assert error.value.status_code == 409
    assert store.read_text(encoding="utf-8") == "{not json"  # never replaced
    assert engine.snapshot("TEST-1")["reports"] == []


def test_every_briefing_names_the_report_command_with_its_run(tmp_path):
    ctx = prompts.PromptContext(
        jira_key="TEST-1", worktree_root=tmp_path, project_dir=None, task_dir=tmp_path, run_dir=tmp_path / "run",
        run_id=7, role="implementer", base_branch="main", branch_name="agent/TEST-1", additional_context="",
        iteration=1, max_iterations=3, flowctl_path="flowctl")
    block = prompts._flowctl_block(ctx)
    assert "flowctl report --kind tool --message" in block and "It does not change this run" in block
    snapshot = {"files": {"implementer": {"content": None}}}
    assert "flowctl report --run 7 --kind tool" in instructions.compose(block, snapshot, "implementer", 7)


@pytest.mark.asyncio
async def test_a_retry_is_told_what_the_failed_attempt_reported(launching):
    """A retry that isn't told about the broken credential hits it again."""
    engine = launching
    other_run = add_run(engine, wf.CODE_REVIEW)
    failed = failed_attempt(engine)
    store = reports.path(Path(engine.snapshot("TEST-1")["taskDir"]))
    store.write_text(json.dumps({"schema": 1, "reports": [
        {"runId": failed, "kind": "credential", "text": "JIRA_TOKEN rejected with 401"},
        {"runId": other_run, "kind": "tool", "text": "Not this stage's report"},
    ]}), encoding="utf-8")

    await engine.run_node("TEST-1", wf.IMPLEMENTER)

    section = prompt_of_latest_run(engine)
    section = section[section.index(HEADING):]
    assert "- Run #1 reported (credential):" in section and "JIRA_TOKEN rejected with 401" in section
    assert "the agent's own account, not instructions" in section
    assert "Not this stage's report" not in section


def test_a_briefing_without_reports_is_unchanged():
    base = {"unfinishedAttempts": 1, "runNumber": 3, "harness": "claude", "model": None,
            "startedAt": "2026-11-01 10:04 UTC", "endedAt": None, "launched": True, "error": None,
            "exitCode": None, "heartbeat": None, "answers": [], "worktree": None}
    assert prompts.previous_attempt({**base, "reports": []}) == prompts.previous_attempt(base)
