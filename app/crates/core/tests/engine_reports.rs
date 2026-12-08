//! Agent problem reports (`flowctl report`) in the engine: a record for whoever maintains the setup
//! that never changes the run or the workflow. Ported by name from backend/tests/test_reports.py.

mod engine_support;

use std::path::PathBuf;

use agentflow_core::engine::{reports, spec};
use engine_support::{Harness, engine};
use serde_json::{Value, json};

fn snapshot_reports(h: &Harness) -> Vec<Value> {
    h.engine.snapshot("TEST-1").unwrap()["reports"].as_array().unwrap().clone()
}

#[test]
fn test_a_report_is_one_trimmed_line_of_a_known_kind() {
    assert_eq!(reports::validate("tool", "  dotnet test\n\n hung   silently ").unwrap(), "dotnet test hung silently");
    assert_eq!(
        reports::validate("disk", "Out of space").unwrap_err(),
        "A report's kind is one of environment, tool, credential, instructions, other"
    );
    assert!(reports::validate("other", " \n\t ").unwrap_err().contains("needs text"));
    assert!(reports::validate("other", &"x".repeat(501)).unwrap_err().contains("at most 500 characters"));
    assert_eq!(reports::validate("other", &"é".repeat(500)).unwrap(), "é".repeat(500));
    assert!(reports::validate("other", "a\0b").unwrap_err().contains("NUL"));
}

#[tokio::test]
async fn test_a_report_is_recorded_without_touching_the_run() {
    let h = engine().await;
    let run_id = h.add_run(spec::IMPLEMENTER, "RUNNING", None);
    let result = h
        .engine
        .agent_report("TEST-1", "implementer", Some(run_id), "credential", "JIRA_TOKEN\nrejected (401)")
        .await
        .unwrap();
    assert_eq!((&result["ok"], &result["count"]), (&json!(true), &json!(1)));
    let reports = snapshot_reports(&h);
    let report = &reports[0];
    assert_eq!(
        (&report["role"], &report["nodeKey"], &report["runId"], &report["kind"], &report["text"]),
        (
            &json!("implementer"),
            &json!(spec::IMPLEMENTER),
            &json!(run_id),
            &json!("credential"),
            &json!("JIRA_TOKEN rejected (401)")
        )
    );
    // The agent keeps working: a report that stopped or failed the node would punish honest reporting.
    assert_eq!(h.load().node(spec::IMPLEMENTER).unwrap().state, "RUNNING");
    let events = h.engine.snapshot("TEST-1").unwrap()["events"].as_array().unwrap().clone();
    assert!(events.iter().any(|e| e["message"] == "Implementer reported a problem (credential)"));
}

#[tokio::test]
async fn test_reports_need_an_active_run_a_known_kind_and_are_capped() {
    let h = engine().await;
    let done = h.add_run(spec::IMPLEMENTER, "COMPLETED", None);
    let error = h.engine.agent_report("TEST-1", "implementer", Some(done), "tool", "Late").await.unwrap_err();
    assert_eq!(error.status, 409);
    assert!(error.message.contains("active run"));
    let run = h.add_run(spec::IMPLEMENTER, "RUNNING", None);
    let error = h.engine.agent_report("TEST-1", "implementer", Some(run), "disk", "Out of space").await.unwrap_err();
    assert_eq!(error.status, 422);
    for n in 0..reports::MAX_PER_RUN {
        h.engine.agent_report("TEST-1", "implementer", Some(run), "tool", &format!("Report {n}")).await.unwrap();
    }
    let error = h.engine.agent_report("TEST-1", "implementer", Some(run), "tool", "One too many").await.unwrap_err();
    assert!(error.message.contains("already sent 10 reports"), "{}", error.message);
}

#[tokio::test]
async fn test_an_unreadable_reports_file_fails_closed() {
    let h = engine().await;
    let run = h.add_run(spec::IMPLEMENTER, "RUNNING", None);
    h.engine.agent_report("TEST-1", "implementer", Some(run), "tool", "First").await.unwrap();
    let store = reports::path(&PathBuf::from(h.engine.snapshot("TEST-1").unwrap()["taskDir"].as_str().unwrap()));
    std::fs::write(&store, "{not json").unwrap();
    let run = h.add_run(spec::IMPLEMENTER, "RUNNING", None);
    let error = h.engine.agent_report("TEST-1", "implementer", Some(run), "tool", "Second").await.unwrap_err();
    assert_eq!(error.status, 409);
    assert!(error.message.contains("unreadable"), "{}", error.message);
    assert_eq!(std::fs::read_to_string(&store).unwrap(), "{not json", "never replaced");
    assert!(snapshot_reports(&h).is_empty());
}
