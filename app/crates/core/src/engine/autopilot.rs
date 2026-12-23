//! Jira autopilot: starts tasks for the tickets `automation` finds and gives the approvals a person
//! normally gives: the requirements, once the Architect has no open questions, and, only with
//! `draftPullRequests` on, the final one. Rust only, and only the desktop app starts the loop.
//!
//! Creating its tasks and briefing their agents is in `autopilot_tickets`; the final approval and
//! the draft pull request are in `autopilot_pr`; the Architect's questions are in
//! `autopilot_questions`.
//!
//! What it may touch is decided by the `autopilot_tasks` marker written with the task: a task a
//! person created never has one. Its agents run without connected services for the task's whole life.
use super::agents::discovery;
use super::approvals::{ApprovalRequest, Approver};
use super::automation::{jql_list, skip_label};
use super::autopilot_questions::{MAX_ASKED, left_open, waits_for_reporter};
use super::launch::{CAPACITY_MESSAGE, RunNodeRequest};
use super::snapshot::workspace;
use super::states::{NodeKind, NodeState, TaskStatus};
use super::store::TaskState;
use super::{Engine, WorkflowError, rules, spec};
use crate::config::JiraAutopilotConfig;
use crate::db::table::{self, Tracked};
use crate::db::{AutopilotTaskRow, AutopilotTicketRow, DbTime, NodeRunRow, TaskRow};
use crate::jira;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Autopilot tasks working at once; one that waits for a person's approval or answer does not count.
pub const MAX_RUNNING: usize = 2;
const TICK: Duration = Duration::from_secs(10);
const SEARCH_EVERY: Duration = Duration::from_secs(120);

/// The refusal for a harness whose access autopilot cannot limit.
pub(super) fn unrestricted(harness: &str) -> String {
    format!(
        "Autopilot tasks only run on Claude Code without --mcp-config, where AgentFlow can turn off connected \
         services; harness '{harness}' is not that"
    )
}

/// Which of `keys` a person has taken away from autopilot: closed, labelled to skip, or no longer
/// theirs. Asking for exactly that means an unreachable Jira or a moved ticket never counts as one.
pub fn taken_away_jql(settings: &JiraAutopilotConfig, keys: &[String]) -> String {
    let label = skip_label(settings).map(|label| format!(" OR labels = {label}")).unwrap_or_default();
    format!(
        "key in ({}) AND (assignee is EMPTY OR assignee != currentUser() OR statusCategory = Done{label})",
        jql_list(keys)
    )
}

/// The newest run of the Architect's discovery stage, if it completed.
pub(super) fn finished_discovery(state: &TaskState) -> Option<&serde_json::Map<String, Value>> {
    let node = state.node(spec::ARCHITECT).ok()?.id;
    let run = state.runs.iter().filter(|run| run.node_id == node).max_by_key(|run| run.id)?;
    (run.state == NodeState::Completed.as_str()).then(|| run.result.0.as_object()).flatten()
}

/// Whether the ticket was copied from Jira. Without it the Architect plans from the title alone.
fn has_ticket(state: &TaskState) -> bool {
    jira::manifest_generation(&workspace(&state.task).context_dir).is_some()
}

const GATES: [&str; 2] = [spec::REQUIREMENTS_GATE, spec::READY_FOR_PR];

fn waits_for_person(state: &TaskState) -> bool {
    let waiting = [NodeState::WaitingForApproval.as_str(), NodeState::WaitingForUser.as_str()];
    state.nodes.iter().any(|n| waiting.contains(&n.state.as_str()))
}

/// The stage autopilot should start: the Architect of a new or sent-back task, or any stage that
/// was only refused for want of a slot. Every other refusal is a person's to settle.
fn startable(state: &TaskState) -> Option<&str> {
    if state.status() != Some(TaskStatus::Active) {
        return None;
    }
    let node = state.nodes.iter().find(|node| {
        let message = node.message.as_deref().unwrap_or_default();
        let architect = node.key == spec::ARCHITECT;
        node.state == NodeState::Ready.as_str()
            && node.kind == NodeKind::Agent.as_str()
            && (message == CAPACITY_MESSAGE && (architect || node.execution_mode == "automatic")
                || architect && (message.is_empty() || message.starts_with("Revise requirements: ")))
    })?;
    Some(&node.key)
}

impl Engine {
    // ------------------------------------------------------------------------------ the loop

    /// Run autopilot in the background. It does nothing until `jira.autopilot.enabled` is set.
    pub fn start_autopilot(self: &Arc<Self>) {
        let weak = Arc::downgrade(self);
        let handle = tokio::spawn(async move {
            let mut searched: Option<Instant> = None;
            loop {
                let Some(engine) = weak.upgrade() else { return };
                if engine.config().jira.autopilot.enabled {
                    let search = searched.is_none_or(|at| at.elapsed() >= SEARCH_EVERY);
                    if search {
                        searched = Some(Instant::now());
                    }
                    engine.autopilot_round(search).await;
                } else {
                    searched = None;
                }
                drop(engine);
                tokio::time::sleep(TICK).await;
            }
        });
        if let Some(previous) = self.autopilot_worker.lock().unwrap_or_else(|p| p.into_inner()).replace(handle) {
            previous.abort();
        }
    }

    fn autopilot_running(&self) -> bool {
        self.autopilot_worker.lock().unwrap_or_else(|p| p.into_inner()).is_some()
    }

    /// One round: with `search`, look at Jira for changed and new tickets; always move its own
    /// tasks on. A Jira failure does not hold up tasks already here.
    pub async fn autopilot_round(&self, search: bool) {
        if !self.config().jira.autopilot.enabled {
            return;
        }
        let looked = if search { Some(self.autopilot_look_at_jira().await) } else { None };
        // Questions first, so an Architect sent back starts in the same round.
        let settled = self.settle_questions(search).await;
        let moved = self.autopilot_advance().await.and(settled);
        let problem = match (looked, moved) {
            (Some(Err(error)), _) | (_, Err(error)) => Some(error.to_string()),
            // Jira was not asked this time, so what it last said still stands.
            (None, Ok(())) => return,
            (Some(Ok(())), Ok(())) => None,
        };
        if let Some(problem) = &problem {
            tracing::warn!(%problem, "Jira autopilot");
        }
        *self.autopilot_problem.lock().unwrap_or_else(|p| p.into_inner()) = problem;
    }

    async fn autopilot_look_at_jira(&self) -> Result<(), WorkflowError> {
        // A deleted ticket makes the first question fail for good; that must not end the pickup.
        let handed_back = self.hand_back_changed_tickets().await;
        self.pick_up_tickets().await?;
        handed_back
    }

    // ------------------------------------------------------------------------------ its tasks

    pub(super) fn autopilot_task(&self, task_id: i64) -> Result<Option<AutopilotTaskRow>, WorkflowError> {
        Ok(self.db.session(|tx| table::select_one(tx, "WHERE task_id = ?1", [task_id]))?)
    }

    /// The Jira ticket a task is for. A linked task's own key is not a Jira key.
    pub(super) fn ticket_key(&self, jira_key: &str) -> String {
        let found = self.db.session(|tx| {
            let of_task = "WHERE task_id = (SELECT id FROM tasks WHERE jira_key = ?1)";
            table::select_one::<AutopilotTaskRow>(tx, of_task, [jira_key.to_uppercase()])
        });
        found.ok().flatten().map_or_else(|| jira_key.to_string(), |marker| marker.ticket_key)
    }

    /// The tasks autopilot still looks after, with their markers, oldest first.
    pub(super) fn autopilot_tasks(&self) -> Result<Vec<(TaskState, AutopilotTaskRow)>, WorkflowError> {
        self.db.session(|tx| {
            let markers: Vec<AutopilotTaskRow> = table::select(tx, "WHERE released_at IS NULL ORDER BY task_id", [])?;
            let mut tasks = Vec::new();
            for marker in markers {
                let task: Option<TaskRow> = table::select_one(tx, "WHERE id = ?1", [marker.task_id])?;
                if let Some(task) = task {
                    tasks.push((TaskState::load(tx, &task.jira_key)?, marker));
                }
            }
            Ok(tasks)
        })
    }

    /// Whether another task fits. Failed and interrupted ones count: they hold their place until
    /// someone looks, so a broken setup cannot burn through the whole sprint.
    pub(super) fn autopilot_has_room(&self) -> Result<bool, WorkflowError> {
        let mut working = 0;
        for (state, _) in self.autopilot_tasks()? {
            let open = matches!(state.status(), Some(TaskStatus::Active | TaskStatus::NeedsHumanReview));
            if open && (!waits_for_person(&state) || self.autopilot_gate(&state)?.is_some()) {
                working += 1;
            }
        }
        Ok(working < MAX_RUNNING)
    }

    /// The approval autopilot gives this task now, if any.
    fn autopilot_gate(&self, state: &TaskState) -> Result<Option<&'static str>, WorkflowError> {
        for gate in GATES {
            if self.autopilot_may_approve(state, gate)? {
                return Ok(Some(gate));
            }
        }
        Ok(None)
    }

    /// Whether autopilot gives this approval: its own task, switched on, and nothing left that needs a
    /// person. For the final one the worktree is still to be compared with the reviewed commit.
    pub(super) fn autopilot_may_approve(&self, state: &TaskState, gate: &str) -> Result<bool, WorkflowError> {
        let ours = self.autopilot_task(state.task.id)?.is_some_and(|marker| marker.released_at.is_none());
        let waiting = GATES.contains(&gate) && state.node(gate)?.state == NodeState::WaitingForApproval.as_str();
        if !ours
            || !waiting
            || !has_ticket(state)
            || !self.config().jira.autopilot.enabled
            || state.status() != Some(TaskStatus::Active)
        {
            return Ok(false);
        }
        if gate == spec::READY_FOR_PR {
            return Ok(self.autopilot_opens_drafts() && self.final_check(state.key())?.0.iter().all(|b| b.soft));
        }
        self.requirements_settled(state)
    }

    /// Whether the Architect left nothing to answer. Read from its last run, because questions.json
    /// keeps the questions of earlier rounds.
    fn requirements_settled(&self, state: &TaskState) -> Result<bool, WorkflowError> {
        let settled = finished_discovery(state)
            .and_then(|result| discovery(result).ok())
            .is_some_and(|result| result.open_questions.is_empty());
        let asked: i64 = self.db.session(|tx| {
            tx.query_row(
                "SELECT COUNT(*) FROM agent_questions WHERE task_id = ?1 AND answered = 0",
                [state.task.id],
                |r| r.get(0),
            )
        })?;
        Ok(settled && asked == 0)
    }

    /// Approve what can be approved, start what can be started, open the draft pull requests of
    /// approved tasks, then create waiting linked tasks.
    async fn autopilot_advance(&self) -> Result<(), WorkflowError> {
        for (state, marker) in self.autopilot_tasks()? {
            let key = state.key().to_string();
            if let Some(gate) = self.autopilot_gate(&state)? {
                if let Err(error) = self.autopilot_approve(&state, gate).await {
                    self.release_from_autopilot(&key, &format!("Autopilot handed this task back: {error}")).await?;
                }
            } else if self.needs_draft_pr(&state, &marker) {
                self.open_autopilot_pr(&state).await?;
            } else {
                self.autopilot_start_stage(&state).await?;
            }
            if key == marker.ticket_key {
                self.create_linked_tasks(&key).await?;
            }
        }
        Ok(())
    }

    async fn autopilot_approve(&self, state: &TaskState, gate: &str) -> Result<(), WorkflowError> {
        let documents =
            workspace(&state.task).requirement_files().map_err(|e| WorkflowError::new(e.to_string(), 500))?;
        let request = ApprovalRequest {
            expected_requirements_digest: Some(rules::documents_digest(&documents)),
            expected_sha: state.task.current_sha.clone(),
            ..Default::default()
        };
        self.approve_as(state.key(), gate, request, Approver::Autopilot).await.map(|_| ())
    }

    async fn autopilot_start_stage(&self, state: &TaskState) -> Result<(), WorkflowError> {
        let Some(node) = startable(state) else { return Ok(()) };
        if !self.agent_slot_free()? {
            return Ok(());
        }
        let started = if has_ticket(state) {
            self.run_node(state.key(), node, RunNodeRequest::default(), true).await.map(|_| ())
        } else {
            Err(WorkflowError::conflict("The ticket could not be copied from Jira"))
        };
        match started {
            Ok(()) => Ok(()),
            Err(error) => self.fail_unstarted_stage(state.key(), node, &error.to_string()).await,
        }
    }

    /// Mark a stage that could not start as failed, so it is not tried every round. The task stays
    /// autopilot's and keeps its place: handing it back would let the next ticket fail the same way.
    async fn fail_unstarted_stage(&self, jira_key: &str, node: &str, error: &str) -> Result<(), WorkflowError> {
        let lock = self.lock(jira_key);
        let held = lock.lock().await;
        let mut state = self.db.session(|tx| TaskState::load(tx, jira_key))?;
        let index = state.node_index(node)?;
        if state.node_state(index) != Some(NodeState::Ready) {
            return Ok(());
        }
        let id = state.nodes[index].id;
        let unfinished = |run: &&mut Tracked<NodeRunRow>| {
            run.node_id == id && NodeState::parse(&run.state).is_some_and(NodeState::is_active)
        };
        if let Some(run) = state.runs.iter_mut().rev().find(unfinished) {
            TaskState::finish_run(run, NodeState::Failed, Some(error.into()));
        }
        state.set_state(index, NodeState::Failed, Some("Autopilot could not start this stage"), Some(error.into()));
        self.db.session(|tx| state.flush(tx))?;
        drop(held);
        self.publish(jira_key).map(|_| ())
    }

    /// Give a task's approvals back to the person. Its agents stay restricted: what they work from
    /// still came from a ticket nobody checked.
    pub async fn release_from_autopilot(&self, jira_key: &str, reason: &str) -> Result<Value, WorkflowError> {
        let lock = self.lock(jira_key);
        let held = lock.lock().await;
        let mut state = self.db.session(|tx| TaskState::load(tx, jira_key))?;
        let marker = self.autopilot_task(state.task.id)?.filter(|marker| marker.released_at.is_none());
        let Some(marker) = marker else {
            return Err(WorkflowError::conflict("Autopilot is not looking after this task"));
        };
        state.log(reason, None, "warning", None);
        if state.status() == Some(TaskStatus::ReadyForPr) {
            let branch = &state.task.branch_name;
            let reason = reason.trim_end_matches('.');
            state.task.status_message = Some(format!("{reason}. Push branch {branch} and open the pull request."));
        }
        self.db.session(|tx| -> rusqlite::Result<()> {
            let released = AutopilotTaskRow { released_at: Some(DbTime::now()), ..marker.clone() };
            table::update(tx, &marker, &released)?;
            state.flush(tx)
        })?;
        drop(held);
        self.publish(jira_key)
    }

    async fn hand_back_changed_tickets(&self) -> Result<(), WorkflowError> {
        let mut tasks = self.autopilot_tasks()?;
        tasks.retain(|(state, marker)| {
            matches!(state.status(), Some(TaskStatus::Active | TaskStatus::NeedsHumanReview))
                || self.needs_draft_pr(state, marker)
        });
        let mut keys: Vec<String> = tasks.iter().map(|(_, marker)| marker.ticket_key.clone()).collect();
        keys.dedup();
        if keys.is_empty() {
            return Ok(());
        }
        let jql = taken_away_jql(&self.config().jira.autopilot, &keys);
        let (issues, _) = self.search_tickets(&jql, "status", keys.len()).await?;
        for (state, AutopilotTaskRow { ticket_key: ticket, .. }) in tasks {
            if issues.iter().any(|issue| issue["key"] == ticket.as_str()) {
                let reason = format!(
                    "Autopilot handed this task back: {ticket} is closed, labelled to skip or no longer assigned to you"
                );
                self.release_from_autopilot(state.key(), &reason).await?;
            }
        }
        Ok(())
    }

    // ------------------------------------------------------------------------------ status

    /// The snapshot's `autopilot`: the ticket, whether autopilot still looks after the task, and the
    /// stages it is about to move on by itself (so nobody is asked to).
    pub(super) fn autopilot_snapshot(&self, task: &TaskRow) -> Result<Option<Value>, WorkflowError> {
        let Some(marker) = self.autopilot_task(task.id)? else { return Ok(None) };
        let active = marker.released_at.is_none();
        let mut handles: Vec<String> = Vec::new();
        let mut open_questions = Vec::new();
        let mut asked_reporter = false;
        // The task list asks this for every task; a finished one has nothing left to handle.
        if [TaskStatus::Active.as_str(), TaskStatus::ReadyForPr.as_str()].contains(&task.status.as_str()) {
            let state = self.db.session(|tx| TaskState::load(tx, &task.jira_key))?;
            open_questions = left_open(&state).map_or(Vec::new(), |(_, questions)| questions);
            if active && self.autopilot_running() && self.config().jira.autopilot.enabled {
                asked_reporter = waits_for_reporter(&state, &marker);
                handles = self.autopilot_handles(&state, &marker, asked_reporter, !open_questions.is_empty())?;
            }
        }
        if asked_reporter {
            open_questions.truncate(MAX_ASKED);
        }
        let draft = task.status == TaskStatus::PrCreated.as_str()
            && marker.approved_sha.is_some()
            && marker.pr_ready_at.is_none();
        Ok(Some(json!({"ticketKey": marker.ticket_key, "active": active, "handles": handles, "draftPr": draft,
                       "askedReporter": asked_reporter, "openQuestions": open_questions})))
    }

    /// The nodes autopilot is about to approve, start or finish itself.
    fn autopilot_handles(
        &self,
        state: &TaskState,
        marker: &AutopilotTaskRow,
        asked_reporter: bool,
        has_questions: bool,
    ) -> Result<Vec<String>, WorkflowError> {
        let mut handles: Vec<String> = self.autopilot_gate(state)?.map(String::from).into_iter().collect();
        // A question Jira refuses to take must not wait unseen.
        let failing = self.autopilot_problem.lock().unwrap_or_else(|p| p.into_inner()).is_some();
        if has_questions && (asked_reporter || !failing) {
            handles.push(spec::REQUIREMENTS_GATE.into());
        }
        if self.needs_draft_pr(state, marker) {
            handles.push(spec::READY_FOR_PR.into());
        }
        handles.extend(startable(state).map(String::from));
        Ok(handles)
    }

    /// Autopilot's state for the Settings page.
    pub fn autopilot_status(&self) -> Result<Value, WorkflowError> {
        let (tickets, markers, tasks) = self.db.session(|tx| -> rusqlite::Result<_> {
            Ok((
                table::select::<AutopilotTicketRow>(tx, "ORDER BY created_at DESC LIMIT 50", [])?,
                table::select::<AutopilotTaskRow>(tx, "ORDER BY task_id", [])?,
                table::select::<TaskRow>(tx, "WHERE id IN (SELECT task_id FROM autopilot_tasks)", [])?,
            ))
        })?;
        let tickets = tickets.iter().map(|ticket| {
            let own = markers.iter().filter(|marker| marker.ticket_key == ticket.ticket_key);
            let tasks = own.filter_map(|marker| {
                let task = tasks.iter().find(|task| task.id == marker.task_id)?;
                Some(json!({"jiraKey": task.jira_key, "status": task.status, "active": marker.released_at.is_none()}))
            });
            json!({"key": ticket.ticket_key, "state": ticket.state, "problem": ticket.problem,
                   "tasks": tasks.collect::<Vec<_>>()})
        });
        Ok(json!({
            "enabled": self.config().jira.autopilot.enabled,
            "draftPullRequests": self.config().jira.autopilot.draft_pull_requests,
            "askReporter": self.config().jira.autopilot.ask_reporter,
            "draftsProblem": self.autopilot_drafts_refusal(),
            "running": self.autopilot_running(),
            "limit": MAX_RUNNING,
            "problem": self.autopilot_problem.lock().unwrap_or_else(|p| p.into_inner()).clone(),
            "tickets": tickets.collect::<Vec<_>>(),
        }))
    }

    /// Why autopilot cannot open draft pull requests now.
    pub fn autopilot_drafts_refusal(&self) -> Option<&'static str> {
        (!self.config().github.pr_sync).then_some(
            "Turn on github.prSync in config.json first: without it AgentFlow can't see when you mark a draft ready",
        )
    }

    /// Why autopilot cannot be switched on now: no Jira connection, or a stage on a harness whose
    /// access cannot be limited.
    pub fn autopilot_refusal(&self) -> Option<String> {
        let config = self.config();
        if !config.jira.missing().is_empty() {
            return Some("Connect AgentFlow to Jira in Settings first".into());
        }
        let agents = &config.agents;
        let roles = [&agents.architect, &agents.implementer, &agents.code_reviewer, &agents.security_reviewer];
        let harnesses = self.harnesses();
        let refused = roles
            .into_iter()
            .chain(agents.orchestrator.as_ref())
            .find(|agent| harnesses.get(&agent.harness).ok().and_then(|adapter| adapter.unattended()).is_none())?;
        Some(unrestricted(&refused.harness))
    }
}
