//! The end of an autopilot task. Nobody looks before the draft appears, so these are mostly about
//! what must stop it, and about never opening a second pull request or moving a ticket too early.
mod engine_support;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use agentflow_core::chat::notices::notices;
use agentflow_core::config::GitHubConfig;
use agentflow_core::db::table;
use agentflow_core::db::{Database, DbTime, Json, RunEvidenceRow, new_uid};
use agentflow_core::engine::approvals::ApprovalRequest;
use agentflow_core::engine::spec;
use agentflow_core::github::{DraftPullRequest, GitHubError, GitHubSource, PullRequest};
use agentflow_core::jira::{HttpReply, JiraError, JiraTransport};
use agentflow_core::vcs::Outcome;
use engine_support::{Harness, SHA, engine};
use serde_json::{Value, json};

const URL: &str = "https://github.com/acme/repo/pull/7";
const LINKED: &str = "TEST-1-API";
const LINKED_URL: &str = "https://github.com/acme/api/pull/3";

fn pr(url: &str, state: &str, is_draft: bool) -> PullRequest {
    PullRequest {
        url: url.into(),
        state: state.into(),
        created_at: DbTime::now(),
        merged_at: (state == "MERGED").then(DbTime::now),
        head_sha: Some(SHA.into()),
        base_branch: Some("main".into()),
        is_draft,
    }
}

/// GitHub with the pull requests in `prs`. Opening one adds it, unless `refuses`.
#[derive(Default)]
struct Hub {
    prs: Mutex<Vec<PullRequest>>,
    refuses: Mutex<bool>,
    /// gh reports a failure although GitHub made the pull request.
    fails_after: Mutex<bool>,
    created: Mutex<Vec<(String, String, String)>>,
}

#[async_trait::async_trait]
impl GitHubSource for Hub {
    async fn pull_requests_for_branch(
        &self,
        _: &GitHubConfig,
        _: &str,
        _: &str,
    ) -> Result<Vec<PullRequest>, GitHubError> {
        Ok(self.prs.lock().unwrap().clone())
    }
    async fn pull_request(&self, _: &GitHubConfig, url: &str) -> Result<PullRequest, GitHubError> {
        let prs = self.prs.lock().unwrap();
        prs.iter().find(|pr| pr.url == url).cloned().ok_or_else(|| GitHubError::lookup("no such pull request"))
    }
    async fn retarget(&self, _: &GitHubConfig, _: &str, _: &str) -> Result<(), GitHubError> {
        unreachable!("autopilot never retargets")
    }
    async fn create_draft(&self, _: &GitHubConfig, draft: DraftPullRequest<'_>) -> Result<String, GitHubError> {
        let body = std::fs::read_to_string(draft.body_file).unwrap();
        let target = format!("{} {} -> {}", draft.repo, draft.branch, draft.base);
        self.created.lock().unwrap().push((target, draft.title.into(), body));
        if *self.refuses.lock().unwrap() {
            return Err(GitHubError::lookup("drafts are not available here"));
        }
        self.prs.lock().unwrap().push(pr(URL, "OPEN", true));
        if *self.fails_after.lock().unwrap() {
            return Err(GitHubError::lookup("gh timed out"));
        }
        Ok(URL.into())
    }
}

/// A Jira that only knows how to move a ticket.
#[derive(Default)]
struct Jira {
    moved: Mutex<Vec<String>>,
}

#[async_trait::async_trait]
impl JiraTransport for Jira {
    async fn request(
        &self,
        method: &str,
        url: &str,
        _: HashMap<String, String>,
        _: Option<Value>,
        _: u64,
        _: Duration,
    ) -> Result<HttpReply, JiraError> {
        if method == "POST" && url.contains("/transitions") {
            self.moved.lock().unwrap().push(url.into());
        }
        let body = json!({"fields": {"summary": "The fee is wrong", "status": {"name": "To Do"}},
            "transitions": [{"id": "1", "to": {"name": "In Code Review"}}], "issues": []});
        Ok(HttpReply { status: 200, headers: HashMap::new(), body: serde_json::to_vec(&body).unwrap() })
    }
}

struct Rig {
    h: Harness,
    hub: Arc<Hub>,
    jira: Arc<Jira>,
}

fn assessment() -> Value {
    json!({"requirementsVerified": true, "overallRisk": "LOW", "taskSummary": "The card fee is right again.",
        "testsPerformed": "Ran the fee tests.", "outstandingUncertainty": []})
}

fn implementation() -> Value {
    json!({"tests": {"executed": 3, "passed": 3, "failed": 0}, "assumptions": ["The fee is per card"]})
}

/// TEST-1 as an autopilot task whose checks have all passed, waiting for the final approval.
async fn rig() -> Rig {
    let h = engine().await;
    h.configure(|config| {
        config.jira.enabled = true;
        config.jira.base_url = Some("https://jira.example.test".into());
        config.jira.email = Some("test@example.test".into());
        config.jira.api_token = Some("fixture-token".into());
        config.jira.pr_created_transition_status = Some("In Code Review".into());
        config.jira.autopilot.enabled = true;
        config.jira.autopilot.draft_pull_requests = true;
        config.github.pr_sync = true;
    });
    let hub = Arc::new(Hub::default());
    h.engine.set_github_source(hub.clone());
    let jira = Arc::new(Jira::default());
    h.engine.set_jira_transport(jira.clone());
    h.git.returns("remote_url", Outcome::Ok(json!("https://github.com/acme/repo.git")));
    h.git.returns("branch_sha", Outcome::Ok(json!(SHA)));
    let context = h.task_dir().join("TEST-1/context");
    std::fs::create_dir_all(&context).unwrap();
    std::fs::write(context.join("jira-manifest.json"), json!({"syncGeneration": 1}).to_string()).unwrap();
    std::fs::write(context.join("jira-issue.md"), "# TEST-1: Fee\n\n## Description\n\nWrong\n\n## Comments (0)\n")
        .unwrap();
    let rig = Rig { h, hub, jira };
    rig.sql("INSERT INTO autopilot_tasks (uid, task_id, ticket_key) SELECT 'a', id, jira_key FROM tasks");
    rig.h.add_run(spec::ARCHITECT, "COMPLETED", Some(json!({"openQuestions": []})));
    rig.implemented(implementation(), json!({"sha": SHA, "commands": [{"exitCode": 0}], "passed": true}));
    rig.h.add_run(spec::CODE_REVIEW, "COMPLETED", Some(json!({"verdict": "approved"})));
    rig.h.add_run(spec::SECURITY_REVIEW, "COMPLETED", Some(json!({"verdict": "approved"})));
    rig.h.add_run(spec::FINAL_ARCHITECT, "COMPLETED", Some(assessment()));
    rig.sql(
        "UPDATE workflow_nodes SET state = CASE key WHEN 'ready_for_pr' THEN 'WAITING_FOR_APPROVAL' ELSE 'COMPLETED' END",
    );
    // Otherwise the tests of what stops it would pass for the wrong reason.
    assert_eq!(rig.h.engine.snapshot("TEST-1").unwrap()["blockers"], json!([]));
    rig
}

impl Rig {
    fn sql(&self, sql: &str) {
        self.h.engine.db.session(|tx| tx.execute_batch(sql)).unwrap();
    }

    fn implemented(&self, result: Value, verification: Value) {
        let mut evidence = RunEvidenceRow {
            uid: new_uid(),
            run_id: self.h.add_run(spec::IMPLEMENTER, "COMPLETED", Some(result)),
            requirements_digest: None,
            verification: Json(verification),
            usage: Json(Value::Null),
            confirmed_model: None,
            billing_mode: "unknown".into(),
        };
        self.h.engine.db.session(|tx| table::insert(tx, &mut evidence)).unwrap();
    }

    /// The implementer names `failures`, and the reviewer saw `on_base` fail without the change.
    fn failing(&self, failures: &[&str], on_base: Value) {
        let tests =
            json!({"executed": 5, "passed": 5 - failures.len(), "failed": failures.len(), "failures": failures});
        let passed = json!({"sha": SHA, "commands": [{"exitCode": 0}], "passed": true});
        self.implemented(json!({"tests": tests}), passed);
        self.h.add_run(spec::CODE_REVIEW, "COMPLETED", Some(json!({"baseFailures": on_base})));
    }

    async fn round(&self) {
        self.h.engine.autopilot_round(false).await;
        assert_eq!(self.h.engine.autopilot_status().unwrap()["problem"], Value::Null);
    }

    fn status(&self) -> String {
        self.h.load().task.status.clone()
    }

    fn message(&self) -> String {
        self.h.load().task.status_message.clone().unwrap_or_default()
    }

    fn active(&self) -> bool {
        self.h.engine.snapshot("TEST-1").unwrap()["autopilot"]["active"] == true
    }

    fn created(&self) -> Vec<(String, String, String)> {
        self.hub.created.lock().unwrap().clone()
    }

    fn body(&self) -> String {
        self.created()[0].2.clone()
    }

    fn moves(&self) -> usize {
        self.jira.moved.lock().unwrap().len()
    }

    /// The person's PR on GitHub changes, and AgentFlow looks.
    async fn sees(&self, key: &str, pull: PullRequest) {
        self.h.engine.apply_github_pr(key, &pull).await.unwrap();
    }

    fn columns(&self, table: &str) -> Vec<String> {
        let sql = format!("SELECT name FROM pragma_table_info('{table}') WHERE name != 'id'");
        let read = |tx: &rusqlite::Transaction| {
            tx.prepare(&sql)?.query_map([], |row| row.get(0))?.collect::<rusqlite::Result<_>>()
        };
        self.h.engine.db.session(read).unwrap()
    }

    /// A second task for the same ticket, in another repository, whose draft is open.
    fn link(&self) {
        let columns = self.columns("tasks");
        let nodes = self.columns("workflow_nodes");
        let rest = nodes.iter().filter(|column| *column != "task_id").cloned().collect::<Vec<_>>().join(", ");
        let nodes = format!("task_id, {rest}");
        let copied = columns.iter().map(|column| match column.as_str() {
            "jira_key" => format!("'{LINKED}'"),
            "pr_url" => format!("'{LINKED_URL}'"),
            "status" => "'PR_CREATED'".into(),
            other => other.to_string(),
        });
        let (names, values) = (columns.join(", "), copied.collect::<Vec<_>>().join(", "));
        self.sql(&format!(
            "INSERT INTO tasks ({names}) SELECT {values} FROM tasks;
             INSERT INTO autopilot_tasks (uid, task_id, ticket_key) SELECT 'b', id, 'TEST-1' FROM tasks
             WHERE jira_key = '{LINKED}';
             INSERT INTO workflow_nodes ({nodes}) SELECT (SELECT id FROM tasks WHERE jira_key = '{LINKED}'), {rest}
             FROM workflow_nodes;"
        ));
    }
}

// what stops it ----------------------------------------------------------------------------------

#[tokio::test]
async fn test_the_final_approval_is_a_persons_unless_drafts_are_switched_on() {
    for (drafts, pr_sync) in [(false, true), (true, false)] {
        let rig = rig().await;
        rig.h.configure(|config| {
            config.jira.autopilot.draft_pull_requests = drafts;
            config.github.pr_sync = pr_sync;
        });

        rig.round().await;
        rig.round().await;

        assert_eq!((rig.status().as_str(), rig.created().len()), ("ACTIVE", 0));
        assert!(rig.active(), "it waits for the person like any other approval");
    }
}

/// Each of these alone: a serious one leaves the task to the person, the others go in the text.
#[tokio::test]
async fn test_only_what_is_not_serious_gets_past_the_final_gate() {
    type Change = fn(&Rig);
    let serious: [(&str, Change); 12] = [
        ("failing tests", |rig| {
            rig.implemented(
                json!({"tests": {"executed": 2, "passed": 1, "failed": 1}}),
                json!({"sha": SHA, "commands": [{"exitCode": 0}], "passed": true}),
            )
        }),
        ("failed commands", |rig| {
            rig.implemented(implementation(), json!({"sha": SHA, "commands": [{"exitCode": 1}], "passed": false}))
        }),
        ("commands that never ran", |rig| {
            rig.h.add_run(spec::IMPLEMENTER, "COMPLETED", Some(implementation()));
        }),
        ("commands run on another commit", |rig| {
            rig.implemented(implementation(), json!({"sha": "b".repeat(40), "commands": [], "passed": false}))
        }),
        ("overall risk", |rig| final_says(rig, json!({"overallRisk": "HIGH"}))),
        ("security risk", |rig| final_says(rig, json!({"securityRisk": "High: a new endpoint"}))),
        ("regression risk", |rig| final_says(rig, json!({"regressionRisk": "HIGH"}))),
        ("an empty assessment", |rig| final_says(rig, json!({"taskSummary": ""}))),
        ("an open question", |rig| {
            rig.h.add_run(spec::ARCHITECT, "COMPLETED", Some(json!({"openQuestions": ["Which fee?"]})));
        }),
        ("a review of an older commit", |rig| {
            rig.sql(
                "UPDATE node_runs SET expected_sha = 'old' WHERE node_id = \
            (SELECT id FROM workflow_nodes WHERE key = 'security_review')",
            )
        }),
        ("an open blocking finding", |rig| {
            rig.sql(
                "INSERT INTO review_findings (task_id, finding_id, type, \
            iteration, severity, blocking, title, status, created_at, occurrence) SELECT id, 'CODE-001', \
            'code-review', review_iteration, 'high', 1, 'Broken', 'open', created_at, 1 FROM tasks",
            )
        }),
        ("changed requirements", |rig| {
            std::fs::write(rig.h.task_dir().join("TEST-1/requirements/requirements.md"), "Something else").unwrap()
        }),
    ];
    for (name, change) in serious {
        let rig = rig().await;
        change(&rig);
        rig.round().await;
        rig.round().await;
        assert_eq!((rig.status().as_str(), rig.created().len()), ("ACTIVE", 0), "{name}");
        assert_eq!(rig.h.git.calls_of("push_branch").len(), 0, "{name}");
    }

    let listed: [(&str, Change); 5] = [
        ("no verification commands are configured", |rig| {
            rig.implemented(implementation(), json!({"sha": SHA, "commands": [], "passed": false}))
        }),
        ("test results are not confirmed: Nothing to run", |rig| {
            rig.implemented(
                json!({"tests": {"notes": "Nothing to run"}}),
                json!({"sha": SHA, "commands": [{"exitCode": 0}], "passed": true}),
            )
        }),
        ("did not confirm that this does everything the ticket asks for", |rig| {
            final_says(rig, json!({"requirementsVerified": false}))
        }),
        ("Rounding on refunds", |rig| final_says(rig, json!({"outstandingUncertainty": ["Rounding on refunds"]}))),
        ("1 file(s) touched since the checkpoint", |rig| {
            rig.h.git.returns("dirty_paths", Outcome::Ok(json!([" M notes.txt"])))
        }),
    ];
    for (text, change) in listed {
        let rig = rig().await;
        change(&rig);
        rig.round().await;
        rig.round().await;
        assert_eq!(rig.status(), "PR_CREATED", "{text}");
        let body = rig.body();
        let first = body.split("## What changed").next().unwrap();
        assert!(first.contains("## Check first") && first.contains(text), "{text}: {body}");
    }
}

fn final_says(rig: &Rig, change: Value) {
    let mut result = assessment();
    result.as_object_mut().unwrap().extend(change.as_object().unwrap().clone());
    rig.h.add_run(spec::FINAL_ARCHITECT, "COMPLETED", Some(result));
}

/// Old failures must not hold every ticket back, but only the reviewer's own run proves one is old.
#[tokio::test]
async fn test_failing_tests_pass_only_when_the_reviewer_saw_every_one_fail_without_the_change() {
    let seen = |test: &str| json!({"test": test, "evidence": "Same timeout at abc123"});
    let rig_with = async |failures: &[&str], on_base: Value| {
        let rig = rig().await;
        rig.failing(failures, on_base);
        rig
    };
    let refused = [
        rig_with(&["Fees.Card", "Fees.Cash"], json!([seen("Fees.Card")])).await,
        rig_with(&["Fees.Card"], json!([{"test": "Fees.Card", "evidence": " "}])).await,
        rig_with(&["Fees.Card"], json!([seen("Fees.Other")])).await,
        rig_with(&["Fees.Card"], json!("all of them")).await,
    ];
    for rig in refused {
        rig.round().await;
        assert_eq!(rig.status(), "ACTIVE");
    }
    // Fewer names than failures: the rest could be new.
    let rig = rig_with(&["Fees.Card"], json!([seen("Fees.Card")])).await;
    rig.implemented(
        json!({"tests": {"executed": 5, "passed": 3, "failed": 2, "failures": ["Fees.Card"]}}),
        json!({"sha": SHA, "commands": [{"exitCode": 0}], "passed": true}),
    );
    rig.round().await;
    assert_eq!(rig.status(), "ACTIVE");

    let rig = rig_with(&["Fees.Card"], json!([seen("Fees.Card")])).await;
    rig.round().await;
    rig.round().await;
    assert_eq!(rig.status(), "PR_CREATED");
    assert!(rig.body().contains("Fees.Card: Same timeout at abc123"), "{}", rig.body());
}

#[tokio::test]
async fn test_the_reviewer_is_asked_to_check_the_base_only_when_tests_fail() {
    for (failures, asked) in [(json!([]), false), (json!(["Fees.Card"]), true)] {
        let rig = rig().await;
        rig.h.launchable();
        rig.h.configure(|config| config.agents.code_reviewer.harness = "claude".into());
        let tests = json!({"executed": 5, "passed": 4, "failed": 1, "failures": failures});
        rig.h.add_run(spec::IMPLEMENTER, "COMPLETED", Some(json!({"tests": tests})));
        rig.sql("UPDATE workflow_nodes SET state = 'READY' WHERE key = 'code_review'");
        rig.h.engine.run_node("TEST-1", spec::CODE_REVIEW, Default::default(), false).await.unwrap();
        let task = rig.h.load();
        let run = task.runs.last().unwrap();
        let prompt = std::path::Path::new(run.run_dir.as_ref().unwrap()).join("prompt.md");
        let prompt = std::fs::read_to_string(prompt).unwrap();
        assert_eq!(prompt.contains("baseFailures"), asked);
        assert_eq!(prompt.contains("[\"Fees.Card\"]") && prompt.contains("origin/main"), asked);

        // What it answers survives being checked and stored.
        let answer =
            json!({"status": "completed", "reviewedSha": SHA, "findings": [], "baseFailures": [{"test": "T"}]});
        let Value::Object(answer) = answer else { unreachable!() };
        rig.h.engine.agent_complete("TEST-1", "code_reviewer", Some(run.id), answer).await.unwrap();
        assert_eq!(rig.h.load().runs.last().unwrap().result.0["baseFailures"][0]["test"], "T");
    }
}

/// Every stage finishes the way its agent reports it, with no verification commands (the default) and
/// a test that was failing before.
#[tokio::test]
async fn test_what_the_agents_report_leads_to_a_draft_with_the_default_settings() {
    let rig = rig().await;
    rig.h.git.returns("checkpoint", Outcome::Ok(json!([SHA, true])));
    let report = async |node: &str, role: &str, result: Value| {
        let run = rig.h.add_run(node, "RUNNING", None);
        let Value::Object(result) = result else { unreachable!() };
        let answer = rig.h.engine.agent_complete("TEST-1", role, Some(run), result).await.unwrap();
        assert_eq!(answer["ok"], true, "{node}: {answer}");
    };
    let tests = json!({"executed": 5, "passed": 4, "failed": 1, "failures": ["Fees.Card"]});
    report(spec::IMPLEMENTER, "implementer", json!({"status": "completed", "tests": tests})).await;
    rig.round().await;
    assert_eq!(rig.status(), "ACTIVE", "nothing is reviewed yet");
    let reviewed =
        |on_base: Value| json!({"status": "completed", "reviewedSha": SHA, "findings": [], "baseFailures": on_base});
    let seen = json!([{"test": "Fees.Card", "evidence": "Same timeout at abc123"}]);
    report(spec::CODE_REVIEW, "code_reviewer", reviewed(seen)).await;
    report(spec::SECURITY_REVIEW, "security_reviewer", reviewed(Value::Null)).await;
    report(spec::FINAL_ARCHITECT, "architect", assessment()).await;

    rig.round().await;
    rig.round().await;

    assert_eq!(rig.status(), "PR_CREATED", "{:?}", rig.h.engine.snapshot("TEST-1").unwrap()["blockers"]);
    let body = rig.body();
    assert!(
        body.contains("no verification commands are configured") && body.contains("Same timeout at abc123"),
        "{body}"
    );
}

// the draft --------------------------------------------------------------------------------------

#[tokio::test]
async fn test_a_clean_task_becomes_a_draft_and_the_ticket_moves_once_it_is_marked_ready() {
    let rig = rig().await;

    rig.round().await;
    assert_eq!(rig.status(), "READY_FOR_PR");
    let approved = rig.h.engine.snapshot("TEST-1").unwrap();
    let said = |text: &str| {
        approved["events"].as_array().unwrap().iter().any(|e| e["message"].as_str().unwrap().contains(text))
    };
    assert!(said("Final approval by autopilot") && !said("Human"));
    rig.round().await;

    assert_eq!(rig.status(), "PR_CREATED");
    let created = rig.created();
    assert_eq!(created.len(), 1);
    assert_eq!(created[0].0, "github.com/acme/repo agent/TEST-1 -> main");
    assert!(created[0].1.starts_with("TEST-1: "));
    for part in [
        "[TEST-1](https://jira.example.test/browse/TEST-1)",
        "The card fee is right again.",
        "- The fee is per card",
        "Approved scope with required behavior",
    ] {
        assert!(created[0].2.contains(part), "{part}: {}", created[0].2);
    }
    assert!(!created[0].2.contains("Check first"), "nothing to check first");
    assert_eq!(rig.h.git.calls_of("push_branch").len(), 1);

    // PR sync sees the draft over and over.
    rig.sees("TEST-1", pr(URL, "OPEN", true)).await;
    rig.round().await;
    assert_eq!((rig.moves(), rig.created().len()), (0, 1), "a draft is not in review yet");

    rig.sees("TEST-1", pr(URL, "OPEN", false)).await;
    assert_eq!(rig.moves(), 1);
    // Back to draft and ready again, or simply looked at again: the ticket may be further on by now.
    rig.sees("TEST-1", pr(URL, "OPEN", true)).await;
    rig.sees("TEST-1", pr(URL, "OPEN", false)).await;
    rig.sees("TEST-1", pr(URL, "MERGED", false)).await;
    assert_eq!((rig.moves(), rig.status().as_str()), (1, "MERGED"));
}

#[tokio::test]
async fn test_a_pull_request_that_is_already_there_is_used_instead_of_a_second_one() {
    // The app closed between opening it and writing it down.
    let rig = rig().await;
    rig.round().await;
    rig.hub.prs.lock().unwrap().push(pr(URL, "OPEN", true));
    rig.round().await;
    assert_eq!((rig.status().as_str(), rig.created().len()), ("PR_CREATED", 0));
    assert_eq!(rig.h.git.calls_of("push_branch").len(), 0);
}

#[tokio::test]
async fn test_a_failure_reported_after_github_made_it_is_not_a_failure() {
    let rig = rig().await;
    *rig.hub.fails_after.lock().unwrap() = true;
    rig.round().await;
    rig.round().await;
    assert_eq!((rig.status().as_str(), rig.created().len()), ("PR_CREATED", 1));
    assert!(rig.active());
}

#[tokio::test]
async fn test_a_draft_that_cannot_be_opened_is_tried_once_and_left_to_the_person() {
    let rig = rig().await;
    *rig.hub.refuses.lock().unwrap() = true;
    for _ in 0..3 {
        rig.round().await;
    }
    assert_eq!((rig.status().as_str(), rig.created().len()), ("READY_FOR_PR", 1));
    assert!(!rig.active());
    assert!(rig.message().contains("drafts are not available here. Push branch agent/TEST-1"), "{}", rig.message());
}

#[tokio::test]
async fn test_only_the_approved_commit_is_pushed() {
    // Something was committed after the review, before or after autopilot approved.
    let rig = rig().await;
    rig.h.git.returns("head_sha", Outcome::Ok(json!("b".repeat(40))));
    rig.round().await;
    assert_eq!((rig.status().as_str(), rig.active()), ("ACTIVE", false));

    let rig = self::rig().await;
    rig.round().await;
    rig.h.git.returns("branch_sha", Outcome::Ok(json!("b".repeat(40))));
    rig.round().await;
    assert_eq!((rig.status().as_str(), rig.active()), ("READY_FOR_PR", false));
    assert_eq!((rig.h.git.calls_of("push_branch").len(), rig.created().len()), (0, 0));
}

#[tokio::test]
async fn test_a_person_stepping_in_during_the_push_stops_it() {
    for change in [
        "UPDATE autopilot_tasks SET released_at = '2026-01-01 00:00:00.000000'",
        "UPDATE tasks SET status = 'CANCELLED'",
    ] {
        let rig = rig().await;
        rig.round().await;
        let engine = rig.h.engine.clone();
        rig.h.git.before("push_branch", move || engine.db.session(|tx| tx.execute_batch(change)).unwrap());
        rig.round().await;
        assert_eq!(rig.created().len(), 0, "{change}");
        assert!(!rig.message().contains("handed this task back"), "{}", rig.message());
    }
}

#[tokio::test]
async fn test_what_a_person_did_by_hand_is_left_alone() {
    // They approved it themselves: opening the pull request is theirs too.
    let rig = rig().await;
    let request = ApprovalRequest { expected_sha: Some(SHA.into()), ..Default::default() };
    rig.h.engine.approve("TEST-1", spec::READY_FOR_PR, request).await.unwrap();
    rig.round().await;
    assert_eq!((rig.status().as_str(), rig.created().len()), ("READY_FOR_PR", 0));

    // They undid "PR created".
    let rig = self::rig().await;
    rig.round().await;
    rig.round().await;
    rig.h.engine.revert_pr_created("TEST-1").await.unwrap();
    rig.round().await;
    assert_eq!((rig.status().as_str(), rig.created().len(), rig.active()), ("READY_FOR_PR", 1, false));
}

#[tokio::test]
async fn test_the_text_shows_an_edited_ticket_and_nothing_private() {
    let rig = rig().await;
    rig.sql("UPDATE autopilot_tasks SET ticket_digest = 'of the old text'");
    let tree = rig.h.tmp().join("tree").join("src").join("fee.rs");
    final_says(&rig, json!({"taskSummary": format!("Changed {}, ask @acme/payments", tree.display())}));
    rig.round().await;
    rig.round().await;
    let body = rig.body();
    assert!(body.contains("The Jira ticket was edited after its plan was approved"), "{body}");
    assert!(body.contains("fee.rs") && !body.contains(&*rig.h.tmp().to_string_lossy()), "{body}");
    assert!(!body.contains("@acme"), "{body}");
}

/// GitHub refuses a longer one, and the draft is only tried once.
#[tokio::test]
async fn test_a_long_text_still_fits_github() {
    let rig = rig().await;
    let doubts = vec!["x @y ".repeat(200); 300];
    final_says(&rig, json!({"outstandingUncertainty": doubts}));
    rig.round().await;
    rig.round().await;
    assert!(rig.body().chars().count() < 65_536 && rig.body().contains("[...]"));
}

// two repositories -------------------------------------------------------------------------------

#[tokio::test]
async fn test_a_ticket_with_two_pull_requests_moves_when_both_are_ready() {
    let rig = rig().await;
    rig.link();
    rig.round().await;
    rig.round().await;
    let body = rig.body();
    assert!(body.contains(LINKED_URL) && body.contains("Merge those first"), "{body}");

    rig.sees("TEST-1", pr(URL, "OPEN", false)).await;
    assert_eq!(rig.moves(), 0);
    rig.sees(LINKED, pr(LINKED_URL, "OPEN", false)).await;
    assert_eq!(rig.moves(), 1);
    assert!(rig.jira.moved.lock().unwrap()[0].contains("/issue/TEST-1/"), "Jira does not know the linked task's key");
}

#[tokio::test]
async fn test_a_linked_task_still_to_come_holds_the_ticket_and_a_cancelled_one_does_not() {
    let target = json!([{"project": "Shared API"}]);
    let waiting = format!(
        "INSERT INTO autopilot_tickets (ticket_key, state, targets, linked, created_at, updated_at, other_reporter) \
         SELECT 'TEST-1', 'STARTED', '[]', '{target}', created_at, updated_at, 0 FROM tasks"
    );
    let rig = rig().await;
    rig.sql(&waiting);
    rig.sql("UPDATE tasks SET status = 'PR_CREATED', pr_url = 'https://github.com/acme/repo/pull/7'");
    rig.sees("TEST-1", pr(URL, "OPEN", false)).await;
    assert_eq!(rig.moves(), 0);

    let rig = self::rig().await;
    rig.link();
    rig.sql(&format!("UPDATE tasks SET status = 'CANCELLED' WHERE jira_key = '{LINKED}'"));
    rig.sql("UPDATE tasks SET status = 'READY_FOR_PR' WHERE jira_key = 'TEST-1'");
    rig.sees("TEST-1", pr(URL, "OPEN", false)).await;
    assert_eq!(rig.moves(), 1);
}

// what people see --------------------------------------------------------------------------------

#[tokio::test]
async fn test_a_pull_request_recorded_by_hand_moves_the_ticket_at_once_only_where_sync_cannot_look() {
    for (pr_sync, moves) in [(false, 1), (true, 0)] {
        let rig = rig().await;
        rig.h.configure(|config| config.github.pr_sync = pr_sync);
        rig.h.set_status("READY_FOR_PR");
        rig.h.engine.mark_pr_created("TEST-1", URL).await.unwrap();
        assert_eq!(rig.moves(), moves);
        rig.sees("TEST-1", pr(URL, "OPEN", false)).await;
        assert_eq!(rig.moves(), 1);
    }
}

#[tokio::test]
async fn test_the_person_hears_about_the_draft_and_not_about_the_step_before_it() {
    let rig = rig().await;
    let notify = ["READY_FOR_PR".to_string(), "WAITING_FOR_APPROVAL".to_string()];
    let said = |snapshot: &Value| notices(snapshot, &notify, false).into_keys().collect::<Vec<_>>();
    rig.round().await;
    let mut approved = rig.h.engine.snapshot("TEST-1").unwrap();
    // Without the desktop app's loop nobody would open it, so the person is told.
    assert_eq!(said(&approved), ["status:READY_FOR_PR"]);
    approved["autopilot"]["handles"] = json!([spec::READY_FOR_PR]);
    assert!(said(&approved).is_empty());

    rig.round().await;
    assert_eq!(said(&rig.h.engine.snapshot("TEST-1").unwrap()), ["pr:draft"]);
    rig.sees("TEST-1", pr(URL, "OPEN", false)).await;
    assert!(said(&rig.h.engine.snapshot("TEST-1").unwrap()).is_empty());
}

#[tokio::test]
async fn test_drafts_have_their_own_switch_and_need_pr_sync() {
    let rig = rig().await;
    let file = rig.h.tmp().join("config.json");
    std::fs::write(&file, "{}").unwrap();
    rig.h.configure(|config| {
        config.jira.autopilot.draft_pull_requests = false;
        config.github.pr_sync = false;
    });
    let on = || Some(json!({"draftPullRequests": true}));
    let (code, body) = rig.h.route("PUT", "/api/jira/autopilot", on()).await;
    assert_eq!(code, 409);
    assert!(body["detail"].as_str().unwrap().contains("github.prSync"), "{body}");

    rig.h.configure(|config| config.github.pr_sync = true);
    let (code, body) = rig.h.route("PUT", "/api/jira/autopilot", on()).await;
    assert_eq!((code, &body["draftPullRequests"], &body["enabled"]), (200, &json!(true), &json!(true)));
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(saved["jira"]["autopilot"], json!({"draftPullRequests": true}));
}

/// 1.2.9 moved the ticket when the pull request was opened. It may be in testing by now.
#[tokio::test]
async fn test_a_ticket_moved_by_an_earlier_version_is_not_moved_again() {
    let rig = rig().await;
    rig.sql(
        "ALTER TABLE autopilot_tasks DROP COLUMN pr_ready_at;
         UPDATE tasks SET status = 'PR_CREATED', pr_url = 'https://github.com/acme/repo/pull/7',
         pr_created_at = '2026-12-23 00:00:00.000000'",
    );
    Database::open(rig.h.engine.db.path()).unwrap().create_all().unwrap();
    rig.sees("TEST-1", pr(URL, "OPEN", false)).await;
    assert_eq!(rig.moves(), 0);
}
