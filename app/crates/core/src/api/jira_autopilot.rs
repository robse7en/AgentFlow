//! Jira autopilot's switch and state on the Settings page, and handing a task back. Rust only.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use serde::Deserialize;
use serde_json::{Value, json};

use super::config::{read_raw, section, update_config, validated, write_config};
use super::{ApiError, ApiResult, App, Body422};

#[derive(Deserialize)]
pub struct Switch {
    enabled: bool,
}

pub async fn status(State(app): State<Arc<App>>) -> ApiResult {
    Ok(Json(app.engine.autopilot_status()?))
}

/// Switch autopilot on or off; it applies at once. Switching on is refused while any stage's agent
/// could reach Jira or GitHub.
pub async fn switch(State(app): State<Arc<App>>, Body422(body): Body422<Switch>) -> ApiResult {
    let _settings = app.settings.lock().await;
    if let Some(refusal) = app.engine.autopilot_refusal().filter(|_| body.enabled) {
        return Err(ApiError::new(409, refusal));
    }
    let mut raw = read_raw(&app.config_file)?;
    let autopilot = section(&mut raw, "jira")?.entry("autopilot").or_insert_with(|| json!({}));
    let autopilot =
        autopilot.as_object_mut().ok_or_else(|| ApiError::new(500, "config.json: jira.autopilot is not an object"))?;
    autopilot.insert("enabled".into(), Value::Bool(body.enabled));
    validated(&raw, 400, None)?;
    write_config(&app.config_file, &raw)?;
    update_config(&app, |config| config.jira.autopilot.enabled = body.enabled);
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
