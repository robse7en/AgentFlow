//! The Jira connection on the Settings page; `backend/agentflow/api/jira_settings.py` is the same in Python.
//!
//! The token is write-only here: responses only say whether one is saved. On systems with a
//! credential store it is kept there, and saving moves a token written in config.json out of the
//! file. A saved token is never sent to, or kept for, a site other than the one it was saved for.

use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::config::{read_raw, section, system_info, update_config, validated, write_config};
use super::{ApiError, ApiResult, App, Body422};
use crate::config::JiraConfig;
use crate::secrets::{Credential, SecretError, jira_entry, saved_token, site_origin};

const URL_PROBLEM: &str = "Use an https:// Jira URL without credentials, query parameters or a fragment.";
const NEW_SITE: &str =
    "Enter an API token for this Jira site. The saved token is only used with the site it was saved for.";

/// Where to sign in, as typed. `api_token` is null to keep the saved token.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Connection {
    base_url: Option<String>,
    email: Option<String>,
    #[serde(default)]
    api_token: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JiraSettings {
    enabled: bool,
    #[serde(flatten)]
    connection: Connection,
    auto_transition_status: Option<String>,
    auto_transition_from_statuses: Vec<String>,
    pr_created_transition_status: Option<String>,
    pr_created_transition_from_statuses: Vec<String>,
}

/// A checked [`Connection`], with the saved token filled in.
struct Checked {
    base_url: Option<String>,
    email: Option<String>,
    token: Option<String>,
}

fn clean(value: &Option<String>) -> Option<String> {
    value.as_deref().map(str::trim).filter(|v| !v.is_empty()).map(String::from)
}

fn clean_list(values: &[String]) -> Vec<String> {
    values.iter().filter_map(|v| clean(&Some(v.clone()))).collect()
}

fn invalid(detail: impl Into<String>) -> ApiError {
    ApiError::new(422, detail)
}

fn failed(error: SecretError) -> ApiError {
    ApiError::new(500, error.to_string())
}

fn checked_url(text: &str) -> Result<String, ApiError> {
    // Characters URL parsers disagree about could make the checked host differ from the one used.
    let ambiguous = text.chars().any(|c| c == '\\' || c.is_whitespace() || c.is_control());
    let url = url::Url::parse(text).map_err(|_| invalid(URL_PROBLEM))?;
    let plain = url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none();
    if ambiguous || !plain || !text.to_lowercase().starts_with("https://") {
        return Err(invalid(URL_PROBLEM));
    }
    Ok(text.trim_end_matches('/').to_string())
}

/// The Jira section saved in config.json now, with its token from the credential store.
fn saved_jira(app: &App, raw: &Map<String, Value>) -> Result<JiraConfig, ApiError> {
    let mut jira = validated(raw, 400, None)?.jira;
    if jira.token().is_none() {
        jira.stored_token =
            saved_token(app.secrets.as_ref(), &app.config_file, jira.base_url.as_deref()).map_err(failed)?;
    }
    Ok(jira)
}

fn check(saved: &JiraConfig, form: &Connection) -> Result<Checked, ApiError> {
    let base_url = clean(&form.base_url).map(|url| checked_url(&url)).transpose()?;
    let typed = clean(&form.api_token);
    if typed.is_some() && base_url.is_none() {
        return Err(invalid("Enter the Jira site URL."));
    }
    let site = base_url.as_deref().and_then(site_origin);
    let same_site = site.is_none() || site == saved.base_url.as_deref().and_then(site_origin);
    if typed.is_none() && saved.token().is_some() && !same_site {
        return Err(invalid(NEW_SITE));
    }
    let token = typed.or_else(|| saved.token().map(String::from));
    Ok(Checked { base_url, email: clean(&form.email), token })
}

/// The URL and token, which signing in needs.
fn required(checked: &Checked) -> Result<(&str, &str), ApiError> {
    let base_url = checked.base_url.as_deref().ok_or_else(|| invalid("Enter the Jira site URL."))?;
    let token = checked.token.as_deref().ok_or_else(|| invalid("Enter an API token."))?;
    Ok((base_url, token))
}

/// Write one setting, replacing the snake_case spelling config.json also accepts.
fn set(jira: &mut Map<String, Value>, key: &str, value: Value) {
    let snake = key.chars().fold(String::new(), |mut name, c| {
        if c.is_ascii_uppercase() {
            name.push('_');
        }
        name.push(c.to_ascii_lowercase());
        name
    });
    if snake != key {
        jira.shift_remove(&snake);
    }
    jira.insert(key.into(), value);
}

/// Save the Jira settings; they apply at once. The credential is written first and put back if
/// config.json cannot be written, so the two never disagree.
pub async fn save(State(app): State<Arc<App>>, Body422(body): Body422<JiraSettings>) -> ApiResult {
    let _settings = app.settings.lock().await;
    let mut raw = read_raw(&app.config_file)?;
    let saved = saved_jira(&app, &raw)?;
    let checked = check(&saved, &body.connection)?;
    if body.enabled {
        required(&checked)?;
    }
    let site = checked.base_url.as_deref().and_then(site_origin).filter(|_| app.secrets.available());
    let credential = site.zip(checked.token.clone()).map(|(site, token)| Credential { site, token });

    let jira = section(&mut raw, "jira")?;
    set(jira, "enabled", json!(body.enabled));
    set(jira, "baseUrl", json!(checked.base_url));
    set(jira, "email", json!(checked.email));
    set(jira, "autoTransitionStatus", json!(clean(&body.auto_transition_status)));
    set(jira, "autoTransitionFromStatuses", json!(clean_list(&body.auto_transition_from_statuses)));
    set(jira, "prCreatedTransitionStatus", json!(clean(&body.pr_created_transition_status)));
    set(jira, "prCreatedTransitionFromStatuses", json!(clean_list(&body.pr_created_transition_from_statuses)));
    let in_file = match (&credential, app.secrets.available()) {
        (Some(_), _) => None,
        // No site to keep it for: a token already in the file stays, a stored one must not land there.
        (None, true) => saved.api_token,
        (None, false) => checked.token,
    };
    set(jira, "apiToken", json!(in_file));
    let mut updated = validated(&raw, 422, None)?.jira;

    let entry = jira_entry(&app.config_file);
    let previous = if credential.is_some() { app.secrets.load(&entry).map_err(failed)? } else { None };
    if let Some(credential) = &credential {
        app.secrets.save(&entry, credential).map_err(failed)?;
    }
    if let Err(error) = write_config(&app.config_file, &raw) {
        if credential.is_some() {
            let restored = match &previous {
                Some(previous) => app.secrets.save(&entry, previous),
                None => app.secrets.delete(&entry),
            };
            if let Err(error) = restored {
                tracing::warn!("{error}");
            }
        }
        return Err(error);
    }
    updated.stored_token = credential.map(|c| c.token);
    update_config(&app, |config| config.jira = updated);
    Ok(Json(system_info(&app)))
}

/// Sign in with the form's values without saving them, and say as whom.
pub async fn test(State(app): State<Arc<App>>, Body422(form): Body422<Connection>) -> ApiResult {
    let mut jira = saved_jira(&app, &read_raw(&app.config_file)?)?;
    let checked = check(&jira, &form)?;
    let (base_url, token) = required(&checked)?;
    jira.base_url = Some(base_url.into());
    jira.api_token = Some(token.into());
    jira.email = checked.email.clone();
    let service = app.engine.jira_service_for(jira).map_err(|e| invalid(e.to_string()))?;
    let account = service.fetch_myself().await.map_err(|e| ApiError::new(502, e.to_string()))?;
    Ok(Json(json!({"account": account})))
}
