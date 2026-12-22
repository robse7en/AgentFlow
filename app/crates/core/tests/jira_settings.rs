//! The Settings page's Jira panel: the token leaves config.json for the credential store, is never
//! returned, and is never used with a site other than the one it was saved for.

mod engine_support;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use agentflow_core::api::{self, App};
use agentflow_core::config::{jira_startup_problem, read_config_with};
use agentflow_core::jira::{HttpReply, JiraError, JiraTransport};
use agentflow_core::secrets::{Credential, NoSecretStore, SecretError, SecretStore, jira_entry};
use axum::body::Body;
use axum::http::Request;
use engine_support::{Harness, engine};
use serde_json::{Value, json};
use tower::ServiceExt;

const SITE: &str = "https://x.atlassian.net";

#[derive(Default)]
struct Memory {
    entries: Mutex<HashMap<String, Credential>>,
    refuses: Mutex<bool>,
}

impl SecretStore for Memory {
    fn available(&self) -> bool {
        true
    }
    fn load(&self, entry: &str) -> Result<Option<Credential>, SecretError> {
        Ok(self.entries.lock().unwrap().get(entry).cloned())
    }
    fn save(&self, entry: &str, credential: &Credential) -> Result<(), SecretError> {
        if *self.refuses.lock().unwrap() {
            return Err(SecretError("store locked".into()));
        }
        self.entries.lock().unwrap().insert(entry.into(), credential.clone());
        Ok(())
    }
    fn delete(&self, entry: &str) -> Result<(), SecretError> {
        self.entries.lock().unwrap().remove(entry);
        Ok(())
    }
}

/// Records each request's URL and Authorization header, and answers /myself.
#[derive(Default)]
struct Jira(Mutex<Vec<(String, String)>>);

#[async_trait::async_trait]
impl JiraTransport for Jira {
    async fn request(
        &self,
        _: &str,
        url: &str,
        headers: HashMap<String, String>,
        _: Option<Value>,
        _: u64,
        _: Duration,
    ) -> Result<HttpReply, JiraError> {
        self.0.lock().unwrap().push((url.into(), headers["Authorization"].clone()));
        Ok(HttpReply { status: 200, headers: HashMap::new(), body: br#"{"displayName": "Ada"}"#.to_vec() })
    }
}

struct Ui {
    harness: Harness,
    app: Arc<App>,
    cookie: String,
    jira: Arc<Jira>,
}

impl Ui {
    async fn new(secrets: Arc<dyn SecretStore>, file: Value) -> Ui {
        let harness = engine().await;
        let config_file = harness.tmp().join("config.json");
        std::fs::write(&config_file, file.to_string()).unwrap();
        let jira = Arc::new(Jira::default());
        harness.engine.set_jira_transport(jira.clone());
        let app = App::around_with(harness.engine.clone(), config_file, secrets);
        let code = app.human.lock().unwrap().pairing_code.clone();
        let mut ui = Ui { harness, app, cookie: String::new(), jira };
        let paired = ui.send("POST", "/api/auth/pair", json!({"code": code})).await;
        ui.cookie = paired.headers()["set-cookie"].to_str().unwrap().split(';').next().unwrap().to_string();
        ui
    }

    async fn send(&self, method: &str, path: &str, body: Value) -> axum::response::Response {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header("host", "127.0.0.1")
            .header("origin", "http://127.0.0.1")
            .header("cookie", &self.cookie)
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        api::router(self.app.clone()).oneshot(request).await.unwrap()
    }

    async fn call(&self, method: &str, path: &str, body: Value) -> (u16, Value) {
        let response = self.send(method, path, body).await;
        let status = response.status().as_u16();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (status, serde_json::from_slice(&bytes).unwrap())
    }

    async fn save(&self, form: Value) -> (u16, Value) {
        self.call("PUT", "/api/config/jira", form).await
    }

    fn file(&self) -> PathBuf {
        self.app.config_file.clone()
    }

    fn text(&self) -> String {
        std::fs::read_to_string(self.file()).unwrap()
    }

    fn live_token(&self) -> Option<String> {
        self.harness.engine.config().jira.token().map(String::from)
    }
}

fn form(changes: Value) -> Value {
    let mut form = json!({
        "enabled": true, "baseUrl": SITE, "email": "a@b.com", "apiToken": null,
        "autoTransitionStatus": null, "autoTransitionFromStatuses": ["To Do"],
        "prCreatedTransitionStatus": "In Code Review", "prCreatedTransitionFromStatuses": ["*"],
    });
    for (key, value) in changes.as_object().unwrap() {
        form[key] = value.clone();
    }
    form
}

#[tokio::test]
async fn a_new_token_goes_to_the_store_and_never_to_the_file_or_the_response() {
    let secrets = Arc::new(Memory::default());
    let ui = Ui::new(secrets.clone(), json!({"workflow": {"maxReviewIterations": 4}})).await;
    let (status, body) = ui.save(form(json!({"baseUrl": format!(" {SITE}/ "), "apiToken": " secret-token "}))).await;
    assert_eq!(status, 200, "{body}");
    let expected = Credential { site: SITE.into(), token: "secret-token".into() };
    assert_eq!(secrets.load(&jira_entry(&ui.file())).unwrap(), Some(expected));
    assert!(!ui.text().contains("secret-token") && !body.to_string().contains("secret-token"));
    assert_eq!((&body["jiraEnabled"], &body["jira"]["tokenLocation"]), (&json!(true), &json!("credentialStore")));
    let file: Value = serde_json::from_str(&ui.text()).unwrap();
    assert_eq!((&file["jira"]["baseUrl"], &file["workflow"]["maxReviewIterations"]), (&json!(SITE), &json!(4)));
    // Live at once, and after a restart.
    assert_eq!(ui.live_token().as_deref(), Some("secret-token"));
    let restarted = read_config_with(&ui.file(), secrets.as_ref()).unwrap();
    assert_eq!(restarted.jira.token(), Some("secret-token"));
    assert!(jira_startup_problem(&restarted).is_none());
    assert!(!restarted.to_json().contains("secret-token"));
}

#[tokio::test]
async fn saving_moves_a_token_out_of_the_file() {
    let secrets = Arc::new(Memory::default());
    let ui = Ui::new(secrets.clone(), json!({"jira": {"enabled": true, "base_url": SITE, "api_token": "old"}})).await;
    let (status, body) = ui.save(form(json!({}))).await;
    assert_eq!(status, 200, "{body}");
    let file: Value = serde_json::from_str(&ui.text()).unwrap();
    assert!(file["jira"]["apiToken"].is_null() && file["jira"].get("api_token").is_none());
    assert_eq!(secrets.load(&jira_entry(&ui.file())).unwrap().unwrap().token, "old");
}

#[tokio::test]
async fn saving_keeps_the_autopilot_rules_written_by_hand() {
    let autopilot = json!({"skipLabel": "mine", "rules": [{"epic": "Billing", "projects": ["billing"]}]});
    let jira = json!({"enabled": true, "baseUrl": SITE, "apiToken": "old", "autopilot": autopilot});
    let ui = Ui::new(Arc::new(Memory::default()), json!({"jira": jira})).await;
    assert_eq!(ui.save(form(json!({}))).await.0, 200);
    let file: Value = serde_json::from_str(&ui.text()).unwrap();
    assert_eq!(file["jira"]["autopilot"], autopilot);
}

#[tokio::test]
async fn the_saved_token_is_never_used_with_another_site() {
    for stored in [false, true] {
        let secrets = Arc::new(Memory::default());
        let ui =
            Ui::new(secrets.clone(), json!({"jira": {"enabled": true, "baseUrl": SITE, "apiToken": "saved"}})).await;
        if stored {
            assert_eq!(ui.save(form(json!({}))).await.0, 200);
        }
        let before = ui.text();
        for other in ["https://evil.example", "https://x.atlassian.net:8443", "https://x.atlassian.net.evil.example"] {
            let test = json!({"baseUrl": other, "email": "a@b.com"});
            for (status, body) in [
                ui.call("POST", "/api/config/jira/test", test).await,
                ui.save(form(json!({"baseUrl": other}))).await,
                ui.save(form(json!({"baseUrl": other, "enabled": false}))).await,
            ] {
                assert!(status == 422 && body["detail"].as_str().unwrap().contains("API token"), "{other}: {body}");
            }
        }
        assert_eq!(ui.text(), before);
        assert!(ui.jira.0.lock().unwrap().is_empty(), "nothing was sent");
        // Nor by editing the file: the stored token stays bound to its site.
        if stored {
            std::fs::write(ui.file(), before.replace(SITE, "https://evil.example")).unwrap();
            let config = read_config_with(&ui.file(), secrets.as_ref()).unwrap();
            assert_eq!(config.jira.token(), None);
            assert!(jira_startup_problem(&config).unwrap().contains("jira.apiToken"));
        }
    }
}

#[tokio::test]
async fn clearing_the_site_does_not_write_the_stored_token_to_the_file() {
    let ui = Ui::new(Arc::new(Memory::default()), json!({})).await;
    assert_eq!(ui.save(form(json!({"apiToken": "stored-token"}))).await.0, 200);
    let (status, body) = ui.save(form(json!({"enabled": false, "baseUrl": ""}))).await;
    assert_eq!(status, 200, "{body}");
    assert!(!ui.text().contains("stored-token"));
    assert_eq!(ui.live_token(), None);
}

#[cfg(windows)]
#[tokio::test]
async fn a_failed_config_write_puts_the_previous_token_back() {
    let secrets = Arc::new(Memory::default());
    let ui = Ui::new(secrets.clone(), json!({})).await;
    assert_eq!(ui.save(form(json!({"apiToken": "first"}))).await.0, 200);
    let mut permissions = std::fs::metadata(ui.file()).unwrap().permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(ui.file(), permissions.clone()).unwrap();
    let (status, _) = ui.save(form(json!({"apiToken": "second"}))).await;
    #[allow(clippy::permissions_set_readonly_false)]
    permissions.set_readonly(false);
    std::fs::set_permissions(ui.file(), permissions).unwrap();
    assert_eq!(status, 500);
    assert_eq!(secrets.load(&jira_entry(&ui.file())).unwrap().unwrap().token, "first");
    assert_eq!(ui.live_token().as_deref(), Some("first"));
}

#[tokio::test]
async fn a_store_that_refuses_the_token_changes_nothing() {
    let secrets = Arc::new(Memory::default());
    *secrets.refuses.lock().unwrap() = true;
    let ui = Ui::new(secrets, json!({})).await;
    let (status, body) = ui.save(form(json!({"apiToken": "t"}))).await;
    assert_eq!((status, &body["detail"]), (500, &json!("store locked")));
    assert_eq!(ui.text(), "{}");
    assert!(!ui.harness.engine.config().jira.enabled);
}

#[tokio::test]
async fn without_a_store_the_token_stays_in_the_file() {
    let ui = Ui::new(Arc::new(NoSecretStore), json!({})).await;
    for token in [json!("t"), Value::Null] {
        let (status, body) = ui.save(form(json!({"apiToken": token}))).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(body["jira"]["tokenLocation"], "configFile");
        assert_eq!(serde_json::from_str::<Value>(&ui.text()).unwrap()["jira"]["apiToken"], "t");
    }
}

#[tokio::test]
async fn incomplete_or_unsafe_settings_are_refused() {
    let ui = Ui::new(Arc::new(Memory::default()), json!({})).await;
    let mut cases = vec![(json!({"baseUrl": ""}), "site URL"), (json!({"apiToken": null}), "API token")];
    for url in [
        "http://x.atlassian.net",
        "https://",
        "x.atlassian.net",
        "https://user:pw@x.atlassian.net",
        "https://x.atlassian.net?a=b",
        "https://x.atlassian.net#a",
        "https://good.example\\@evil.example",
        "https://x.atla ssian.net",
        "https:x.atlassian.net",
    ] {
        cases.push((json!({"baseUrl": url}), "https://"));
    }
    for (changes, problem) in cases {
        let mut body = form(json!({"apiToken": "t"}));
        for (key, value) in changes.as_object().unwrap() {
            body[key] = value.clone();
        }
        let (status, reply) = ui.save(body).await;
        assert!(status == 422 && reply["detail"].as_str().unwrap().contains(problem), "{changes}: {reply}");
    }
    assert_eq!(ui.text(), "{}");
}

#[tokio::test]
async fn testing_signs_in_with_the_form_and_saves_nothing() {
    let secrets = Arc::new(Memory::default());
    let ui = Ui::new(secrets.clone(), json!({})).await;
    let (status, body) =
        ui.call("POST", "/api/config/jira/test", json!({"baseUrl": SITE, "email": "", "apiToken": "typed"})).await;
    assert_eq!((status, body), (200, json!({"account": "Ada"})));
    let expected = vec![(format!("{SITE}/rest/api/2/myself"), "Bearer typed".to_string())];
    assert_eq!(*ui.jira.0.lock().unwrap(), expected);
    assert_eq!(ui.text(), "{}");
    assert!(secrets.entries.lock().unwrap().is_empty());
}
