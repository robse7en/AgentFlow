//! Jira autopilot's switch and state on the Settings page, and handing a task back. Rust only.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use serde::Deserialize;
use serde_json::{Value, json};

use super::config::{read_raw, section, update_config, validated, write_config};
use super::{ApiError, ApiResult, App, Body422};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Switch {
    enabled: Option<bool>,
    draft_pull_requests: Option<bool>,
    ask_reporter: Option<bool>,
}

pub async fn status(State(app): State<Arc<App>>) -> ApiResult {
    Ok(Json(app.engine.autopilot_status()?))
}

/// Switch autopilot, its draft pull requests or its questions on Jira on or off; it applies at once.
/// Switching autopilot on is refused while any stage's agent could reach Jira or GitHub.
pub async fn switch(State(app): State<Arc<App>>, Body422(body): Body422<Switch>) -> ApiResult {
    let _settings = app.settings.lock().await;
    if let Some(refusal) = app.engine.autopilot_refusal().filter(|_| body.enabled == Some(true)) {
        return Err(ApiError::new(409, refusal));
    }
    if let Some(refusal) = app.engine.autopilot_drafts_refusal().filter(|_| body.draft_pull_requests == Some(true)) {
        return Err(ApiError::new(409, refusal));
    }
    let mut raw = read_raw(&app.config_file)?;
    let autopilot = section(&mut raw, "jira")?.entry("autopilot").or_insert_with(|| json!({}));
    let autopilot =
        autopilot.as_object_mut().ok_or_else(|| ApiError::new(500, "config.json: jira.autopilot is not an object"))?;
    if let Some(enabled) = body.enabled {
        autopilot.insert("enabled".into(), Value::Bool(enabled));
    }
    if let Some(drafts) = body.draft_pull_requests {
        autopilot.insert("draftPullRequests".into(), Value::Bool(drafts));
    }
    if let Some(ask) = body.ask_reporter {
        autopilot.insert("askReporter".into(), Value::Bool(ask));
    }
    validated(&raw, 400, None)?;
    write_config(&app.config_file, &raw)?;
    update_config(&app, |config| {
        let autopilot = &mut config.jira.autopilot;
        autopilot.enabled = body.enabled.unwrap_or(autopilot.enabled);
        autopilot.draft_pull_requests = body.draft_pull_requests.unwrap_or(autopilot.draft_pull_requests);
        autopilot.ask_reporter = body.ask_reporter.unwrap_or(autopilot.ask_reporter);
    });
    Ok(Json(app.engine.autopilot_status()?))
}

/// Let autopilot start a ticket again after it failed or its task was deleted.
pub async fn forget(State(app): State<Arc<App>>, Path(ticket): Path<String>) -> ApiResult {
    app.engine.forget_autopilot_ticket(&ticket)?;
    Ok(Json(app.engine.autopilot_status()?))
}

pub async fn release(State(app): State<Arc<App>>, Path(key): Path<String>) -> ApiResult {
    Ok(Json(app.engine.release_from_autopilot(&key, "Human took this task over from autopilot").await?))
}
