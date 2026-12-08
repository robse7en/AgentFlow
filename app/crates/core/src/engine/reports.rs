//! Problems agents report with their task or environment (`flowctl report`), ported from
//! `backend/agentflow/workflow/reports.py` and the engine's `agent_report`.
//!
//! A report is a record on the task, in `<task>/reports.json`, for the human who maintains
//! AgentFlow's setup: a missing file, a rejected credential, a tool that fails without an error,
//! instructions that contradict each other. It never changes workflow state, and the agent carries
//! on (or uses `flowctl fail`). Report text is agent output: shown as plain text, and normalised to
//! one line before it is written.

use std::io::Read;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::lessons::normalize;
use super::snapshot::{iso, workspace};
use super::states::NodeState;
use super::store::TaskState;
use super::{Engine, WorkflowError};
use crate::db::{DbTime, TaskRow, new_uid};

pub const KINDS: [&str; 5] = ["environment", "tool", "credential", "instructions", "other"];
pub const MAX_REPORT_CHARS: usize = 500;
pub const MAX_PER_RUN: usize = 10;
pub const MAX_PER_TASK: usize = 100;
const MAX_FILE_BYTES: u64 = 1024 * 1024;
const FILE: &str = "reports.json";

/// The normalised report, or what to fix.
pub fn validate(kind: &str, text: &str) -> Result<String, String> {
    if !KINDS.contains(&kind) {
        return Err(format!("A report's kind is one of {}", KINDS.join(", ")));
    }
    let line = normalize(text);
    if line.is_empty() {
        return Err("A report needs text".into());
    }
    if line.contains('\0') {
        return Err("A report cannot contain NUL characters".into());
    }
    let length = line.chars().count();
    if length > MAX_REPORT_CHARS {
        return Err(format!("A report is at most {MAX_REPORT_CHARS} characters (this one has {length})"));
    }
    Ok(line)
}

pub fn path(task_dir: &Path) -> PathBuf {
    task_dir.join(FILE)
}

/// The task's reports, oldest first. A missing file is no reports; an unreadable one fails closed.
pub fn read(task_dir: &Path) -> Result<Vec<Value>, String> {
    let target = path(task_dir);
    if !target.exists() {
        return Ok(Vec::new());
    }
    let unreadable = |e: &dyn std::fmt::Display| format!("The task's reports file is unreadable: {e}");
    let mut raw = Vec::new();
    std::fs::File::open(&target)
        .and_then(|f| f.take(MAX_FILE_BYTES + 1).read_to_end(&mut raw))
        .map_err(|e| unreadable(&e))?;
    if raw.len() as u64 > MAX_FILE_BYTES {
        return Err("The task's reports file is too large".into());
    }
    let text = String::from_utf8(raw).map_err(|e| unreadable(&e))?;
    let data: Value = serde_json::from_str(&text).map_err(|e| unreadable(&e))?;
    match (data.get("schema"), data.get("reports")) {
        (Some(schema), Some(Value::Array(items))) if schema == &json!(1) => Ok(items.clone()),
        _ => Err("The task's reports file has an unknown format".into()),
    }
}

impl Engine {
    /// The task's reports for the UI. An unreadable file shows none here; every write fails closed.
    pub(super) fn snapshot_reports(task: &TaskRow) -> Vec<Value> {
        read(&workspace(task).root).unwrap_or_default()
    }

    /// Record a problem an agent hit with its task or environment. Only a record for the human who
    /// maintains the setup: the run and the workflow carry on unchanged.
    pub async fn agent_report(
        &self,
        jira_key: &str,
        role: &str,
        run_id: Option<i64>,
        kind: &str,
        message: &str,
    ) -> Result<Value, WorkflowError> {
        let line = validate(kind, message).map_err(|e| WorkflowError::new(e, 422))?;
        let lock = self.lock(jira_key);
        let held = lock.lock().await;
        let mut state = self.db.session(|tx| TaskState::load(tx, jira_key))?;
        let (node, run) = self.resolve_run(&state, role, run_id)?;
        if !NodeState::parse(&state.runs[run].state).is_some_and(NodeState::is_active)
            || !state.node_state(node).is_some_and(NodeState::is_active)
        {
            return Err(WorkflowError::conflict("Reports require an active run and node"));
        }
        let root = workspace(&state.task).root;
        let mut items = read(&root).map_err(WorkflowError::conflict)?;
        let run_id = state.runs[run].id;
        let from_run = items.iter().filter(|item| item.get("runId") == Some(&json!(run_id))).count();
        if from_run >= MAX_PER_RUN {
            return Err(WorkflowError::conflict(format!("This run already sent {MAX_PER_RUN} reports")));
        }
        if items.len() >= MAX_PER_TASK {
            return Err(WorkflowError::conflict(format!("This task already has {MAX_PER_TASK} reports")));
        }
        let (label, key) = (state.nodes[node].label.clone(), state.nodes[node].key.clone());
        let uid = new_uid();
        items.push(json!({
            "uid": uid, "role": state.nodes[node].role, "nodeKey": key, "nodeLabel": label,
            "runId": run_id, "runNumber": state.runs[run].run_number, "kind": kind, "text": line,
            "createdAt": iso(Some(&DbTime::now())),
        }));
        crate::instructions::atomic_json(&path(&root), &json!({"schema": 1, "reports": items}))
            .map_err(|e| WorkflowError::conflict(format!("Could not save the task's reports: {e}")))?;
        state.log(format!("{label} reported a problem ({kind})"), Some(&key), "info", None);
        self.db.session(|tx| state.flush(tx))?;
        drop(held);
        self.publish(jira_key)?;
        Ok(json!({"ok": true, "uid": uid, "count": from_run + 1}))
    }
}
