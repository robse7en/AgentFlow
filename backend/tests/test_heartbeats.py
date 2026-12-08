import pytest

from sqlalchemy import select

from agentflow.database.models import NodeRun, RunHeartbeat
from agentflow.workflow import default_workflow as wf
from agentflow.workflow.engine import WorkflowError
from test_workflow_safety import add_run, engine, task_state


@pytest.mark.asyncio
async def test_heartbeat_is_coalesced_and_does_not_resume_waiting_work(engine):
    run = add_run(engine, wf.IMPLEMENTER, 'WAITING_FOR_USER')
    before = engine.snapshot('TEST-1')
    for phase in ('implementing', 'testing'):
        await engine.agent_heartbeat('TEST-1', 'implementer', run, phase)
    after = engine.snapshot('TEST-1')
    node = next(n for n in after['nodes'] if n['key'] == wf.IMPLEMENTER)
    assert node['lastRun']['heartbeat']['phase'] == 'testing'
    assert node['lastRun']['heartbeat']['receivedAt']
    assert node['lastRun']['heartbeat']['warningSeconds'] == 600
    assert task_state(engine, wf.IMPLEMENTER) == 'WAITING_FOR_USER'
    assert after['events'] == before['events']
    assert after['currentSha'] == before['currentSha']
    with engine.db.session() as session:
        reports = session.scalars(select(RunHeartbeat).where(RunHeartbeat.run_id == run)).all()
        assert len(reports) == 1
        session.delete(session.get(NodeRun, run))
    with engine.db.session() as session:
        assert session.scalar(select(RunHeartbeat).where(RunHeartbeat.run_id == run)) is None


@pytest.mark.asyncio
async def test_heartbeat_rejects_stale_wrong_role_and_inactive_runs(engine):
    old = add_run(engine, wf.IMPLEMENTER, 'FAILED')
    run = add_run(engine, wf.IMPLEMENTER)
    for role, identity in [('implementer', old), ('architect', run)]:
        with pytest.raises(WorkflowError):
            await engine.agent_heartbeat('TEST-1', role, identity, 'working')
    for state in ('COMPLETED', 'FAILED', 'INTERRUPTED', 'CANCELLED'):
        with engine.db.session() as session:
            session.get(NodeRun, run).state = state
        with pytest.raises(WorkflowError):
            await engine.agent_heartbeat('TEST-1', 'implementer', run, 'working')


@pytest.mark.asyncio
@pytest.mark.parametrize('phase', ['invented', '<script>', 'x' * 1000])
async def test_heartbeat_phase_is_bounded(engine, phase):
    run = add_run(engine, wf.IMPLEMENTER)
    with pytest.raises(WorkflowError):
        await engine.agent_heartbeat('TEST-1', 'implementer', run, phase)


def test_only_observed_runs_are_spared_the_heartbeat_request(tmp_path):
    """The desktop core reads Claude, Codex and Copilot transcripts, so their activity already shows the
    agent is alive. This backend reads none, so its briefings keep asking for heartbeats."""
    from agentflow.workflow import prompts
    ctx = prompts.PromptContext(
        jira_key="TEST-1", worktree_root=tmp_path, project_dir=None, task_dir=tmp_path, run_dir=tmp_path / "run",
        run_id=7, role="implementer", base_branch="main", branch_name="agent/TEST-1", additional_context="",
        iteration=1, max_iterations=3, flowctl_path="flowctl")
    assert "flowctl heartbeat --phase working" in prompts._flowctl_block(ctx)
    observed = prompts._flowctl_block(prompts.PromptContext(**{**ctx.__dict__, "activity_observed": True}))
    assert "heartbeat" not in observed and "flowctl question" in observed


def test_a_retry_mentions_missing_heartbeats_only_when_they_were_asked_for():
    from agentflow.workflow import prompts
    attempt = {"unfinishedAttempts": 1, "runNumber": 3, "harness": "claude", "model": None,
               "startedAt": "2026-11-01 10:04 UTC", "endedAt": None, "launched": True, "error": None,
               "exitCode": None, "heartbeat": None, "answers": [], "worktree": None}
    assert "It sent no progress report." in prompts.previous_attempt(attempt)
    assert "It sent no progress report." not in prompts.previous_attempt({**attempt, "activityObserved": True})
    reported = {**attempt, "activityObserved": True,
                "heartbeat": {"phase": "testing", "receivedAt": "2026-11-01 10:27 UTC"}}
    assert "phase `testing` at 2026-11-01 10:27 UTC" in prompts.previous_attempt(reported)
