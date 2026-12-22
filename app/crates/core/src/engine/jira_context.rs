//! Best-effort Jira context, title retrieval and human-triggered status transitions.
use super::{Engine, store::TaskState};
use crate::jira::{JiraError, JiraService, JiraTransport, TicketSync, TransitionOutcome};
use serde_json::json;
use std::{path::Path, sync::Arc};

impl Engine {
    pub fn set_jira_transport(&self, transport: Arc<dyn JiraTransport>) {
        *self.jira_transport.write().unwrap_or_else(|p| p.into_inner()) = transport;
    }
    pub fn jira_service(&self) -> Result<Option<JiraService>, JiraError> {
        let config = self.config().jira.clone();
        if !config.missing().is_empty() {
            return Ok(None);
        }
        self.jira_service_for(config).map(Some)
    }
    /// A client for `config`, which need not be the live configuration (Settings tries a connection
    /// before saving it).
    pub fn jira_service_for(&self, config: crate::config::JiraConfig) -> Result<JiraService, JiraError> {
        JiraService::with_transport(config, self.jira_transport.read().unwrap_or_else(|p| p.into_inner()).clone())
    }
    pub(crate) async fn sync_jira_context(&self, state: &mut TaskState) {
        if super::lifecycle::is_local_task(&state.task.jira_key) {
            return;
        }
        let result = match self.jira_service() {
            Ok(Some(service)) => {
                let ticket = self.ticket_key(&state.task.jira_key);
                service.sync_ticket(&ticket, &Path::new(&state.task.task_dir).join("context"), false).await
            }
            Ok(None) => return,
            Err(error) => Err(error),
        };
        match result {
            Ok(result) => self.log_jira_sync(state, &result),
            Err(error) => state.log(format!("Could not sync Jira ticket context: {error}"), None, "warning", None),
        }
    }
    pub(crate) fn log_jira_sync(&self, state: &mut TaskState, result: &TicketSync) {
        let problems = !result.skipped.is_empty() || !result.frame_errors.is_empty() || result.comments_error.is_some();
        state.log(format!("Jira context synced: {}", result.summary()), None, if problems { "warning" } else { "info" },
            Some(json!({"added": result.added, "removed": result.removed,
                "skipped": result.skipped.iter().map(|s| json!({"id":s.id,"file":s.filename,"reason":s.reason})).collect::<Vec<_>>(),
                "frames":result.frames,"frameErrors":result.frame_errors})));
    }
    pub(crate) async fn transition_jira(&self, state: &mut TaskState) {
        let config = self.config();
        let Some(target) = config.jira.auto_transition_status.as_deref().filter(|s| !s.is_empty()) else { return };
        if super::lifecycle::is_local_task(&state.task.jira_key) {
            return;
        }
        let result = match self.jira_service() {
            Ok(Some(service)) => {
                let ticket = self.ticket_key(&state.task.jira_key);
                service.transition_to(&ticket, target, &config.jira.auto_transition_from_statuses).await
            }
            Ok(None) => return,
            Err(error) => Err(error),
        };
        match result {
            Ok(true) => state.info(format!("Jira ticket transitioned to {target}")),
            Ok(false) => {}
            Err(error) => state.log(format!("Could not update Jira status: {error}"), None, "warning", None),
        }
    }
    /// Best-effort: move the ticket to `jira.prCreatedTransitionStatus` now the task is PR Created.
    /// Called after that change is flushed and the task lock released, so a slow or failing Jira
    /// never holds it up or undoes it; what happened is logged on the task.
    pub(crate) async fn transition_jira_for_pr(&self, key: &str) {
        let config = self.config();
        let Some(target) = config.jira.pr_created_transition_status.as_deref().filter(|s| !s.is_empty()) else {
            return;
        };
        if super::lifecycle::is_local_task(key) {
            return;
        }
        let result = match self.jira_service() {
            Ok(Some(service)) => {
                let ticket = self.ticket_key(key);
                service.transition(&ticket, target, &config.jira.pr_created_transition_from_statuses).await
            }
            Ok(None) => return,
            Err(error) => Err(error),
        };
        let (message, level) = match result {
            Ok(TransitionOutcome::Moved(current)) => (format!("Jira ticket moved from {current} to {target}"), "info"),
            Ok(TransitionOutcome::Unavailable(current)) => (
                format!(
                    "Jira ticket left in {current}: its workflow has no transition to {target}. Set \
                     jira.prCreatedTransitionStatus to your review status, or null to turn this off."
                ),
                "warning",
            ),
            Ok(TransitionOutcome::NotAllowed(current)) => (
                format!("Jira ticket left in {current}: jira.prCreatedTransitionFromStatuses does not include it"),
                "info",
            ),
            Ok(TransitionOutcome::Already(_)) => return,
            Err(error) => (format!("Could not move the Jira ticket to {target}: {error}"), "warning"),
        };
        let lock = self.lock(key);
        let _held = lock.lock().await;
        // Deleted meanwhile: nothing to log on.
        let Ok(mut state) = self.db.session(|tx| TaskState::load(tx, key)) else { return };
        state.log(message, None, level, None);
        let _ = self.db.session(|tx| state.flush(tx));
    }
    pub(crate) fn queue_jira_title(&self, key: &str) {
        if super::lifecycle::is_local_task(key) {
            return;
        }
        let Ok(Some(service)) = self.jira_service() else { return };
        let mut pending = self.jira_titles.lock().unwrap_or_else(|p| p.into_inner());
        if pending.get(key).is_some_and(|h| !h.is_finished()) {
            return;
        }
        let key = key.to_string();
        let task_key = key.clone();
        let weak = self.me.clone();
        pending.insert(
            key,
            tokio::spawn(async move {
                let Ok(issue) = service.fetch_issue(&task_key).await else { return };
                let Some(title) = issue["fields"]["summary"].as_str().filter(|s| !s.is_empty()) else { return };
                let Some(engine) = weak.upgrade() else { return };
                let lock = engine.lock(&task_key);
                let _held = lock.lock().await;
                let changed = engine.db.session(|tx| -> Result<bool, super::WorkflowError> {
                    let mut state = TaskState::load(tx, &task_key)?;
                    if state.task.jira_title.is_some() {
                        return Ok(false);
                    }
                    state.task.jira_title = Some(title.into());
                    state.flush(tx)?;
                    Ok(true)
                });
                if matches!(changed, Ok(true)) {
                    let _ = engine.publish(&task_key);
                }
            }),
        );
    }
}
