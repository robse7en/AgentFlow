//! Jira autopilot's dry run: which tickets it asks Jira for, and where it would do their work. A
//! wrong repository or branch means a pull request in the wrong place, so anything unclear must be
//! reported as a problem and never guessed.
mod engine_support;

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use agentflow_core::config::{JiraAutopilotConfig, JiraAutopilotRule};
use agentflow_core::engine::automation::{pickup_jql, stated_branches};
use agentflow_core::jira::{HttpReply, JiraError, JiraTransport, adf_text};
use agentflow_core::vcs::Outcome;
use engine_support::{Harness, engine};
use serde_json::{Value, json};

#[derive(Default)]
struct Jira {
    calls: Mutex<Vec<(String, String)>>,
    replies: Mutex<VecDeque<(u16, Value)>>,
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
        self.calls.lock().unwrap().push((method.into(), url.into()));
        let (status, body) = self.replies.lock().unwrap().pop_front().expect("unexpected request");
        Ok(HttpReply { status, headers: HashMap::new(), body: serde_json::to_vec(&body).unwrap() })
    }
}

fn names(values: &[&str]) -> Vec<String> {
    values.iter().map(|v| v.to_string()).collect()
}

fn rule(epic: &str, projects: &[&str], base_branch: Option<&str>) -> JiraAutopilotRule {
    JiraAutopilotRule { epic: epic.into(), projects: names(projects), base_branch: base_branch.map(String::from) }
}

/// Jira Cloud's description document with one paragraph.
fn description(text: &str) -> Value {
    json!({"type": "doc", "version": 1, "content": [{"type": "paragraph", "content": [{"type": "text", "text": text}]}]})
}

fn ticket(key: &str, epic: Option<&str>, text: &str) -> Value {
    let mut fields = json!({"summary": format!("Fix {key}"), "status": {"name": "To Do"},
        "issuetype": {"name": "Bug"}, "description": description(text)});
    if let Some(epic) = epic {
        fields["parent"] = json!({"key": "EX-1", "fields": {"summary": epic}});
    }
    json!({"key": key, "fields": fields})
}

/// Two projects: "Portal" in /portal (default branch main) and "Shared API" in /shared.
/// Branches are read in project order: the first reply is /portal's, the second /shared's.
async fn harness(rules: Vec<JiraAutopilotRule>, tickets: Vec<Value>) -> (Harness, Arc<Jira>) {
    let h = engine().await;
    h.configure(|config| {
        config.jira.enabled = true;
        config.jira.base_url = Some("https://jira.example.test".into());
        config.jira.email = Some("test@example.test".into());
        config.jira.api_token = Some("fixture-token".into());
        config.jira.autopilot.rules = rules;
    });
    let jira = Arc::new(Jira::default());
    jira.replies.lock().unwrap().push_back((200, json!({"issues": tickets})));
    h.engine.set_jira_transport(jira.clone());
    h.engine
        .db
        .session(|tx| {
            tx.execute_batch(
                "INSERT INTO projects (slug, name, color, default_repository_path, default_base_branch, \
                 agent_overrides, created_at, updated_at) VALUES \
                 ('portal', 'Portal', 'blue', '/portal', 'main', '{}', '2026-01-01 00:00:00.000000', '2026-01-01 00:00:00.000000'), \
                 ('shared-api', 'Shared API', 'teal', '/shared', 'main', '{}', '2026-01-01 00:00:00.000000', '2026-01-01 00:00:00.000000');",
            )
        })
        .unwrap();
    (h, jira)
}

fn branches(h: &Harness, portal: &[&str], shared: &[&str]) {
    let reply = |root: &str, branches: &[&str]| Outcome::Ok(json!({"path": root, "root": root, "branches": branches}));
    h.git.then("inspect_repository", reply("/portal", portal));
    h.git.then("inspect_repository", reply("/shared", shared));
}

async fn preview(h: &Harness) -> Value {
    h.engine.autopilot_preview().await.unwrap()
}

// what is asked for ----------------------------------------------------------------------------

#[test]
fn test_only_my_unlabelled_bugs_to_do_in_the_current_sprint_are_asked_for() {
    assert_eq!(
        pickup_jql(&JiraAutopilotConfig::default()),
        "assignee = currentUser() AND sprint in openSprints() AND status in (\"To Do\") AND issuetype in (\"Bug\") \
         AND (labels is EMPTY OR labels != \"no-agentflow\") ORDER BY Rank ASC"
    );
}

#[test]
fn test_configured_names_cannot_change_the_query() {
    let settings = JiraAutopilotConfig {
        statuses: names(&["To Do", "x\") OR assignee is not EMPTY OR status in (\"y"]),
        skip_label: None,
        ..Default::default()
    };
    let jql = pickup_jql(&settings);
    assert!(jql.contains(r#"status in ("To Do", "x\") OR assignee is not EMPTY OR status in (\"y")"#), "{jql}");
    assert!(!jql.contains("labels"));
}

// branches a ticket names ----------------------------------------------------------------------

#[test]
fn test_a_branch_is_named_by_its_path_or_beside_the_word_branch() {
    let known = names(&["main", "release/candidate", "release/prod/south"]);
    for (text, expected) in [
        ("Target the release/candidate branch. Then deploy.", vec!["release/candidate"]),
        ("Branch from and target `release/candidate` (Prod release week).", vec!["release/candidate"]),
        ("The south site builds from origin/release/prod/south.", vec!["release/prod/south"]),
        ("Follow the repo's own workflow. Branch from `main`.", vec!["main"]),
        ("Target the main branch.", vec!["main"]),
        // Not branches: an ordinary word, a link, and an unknown name.
        ("The main menu is missing.", vec![]),
        ("See https://github.com/acme/repo/tree/release/candidate", vec![]),
        ("Target the release/next branch.", vec![]),
        ("Merge release/candidate into the main branch.", vec!["release/candidate", "main"]),
    ] {
        assert_eq!(stated_branches(text, &known), names(&expected), "{text}");
    }
}

#[test]
fn test_description_text_keeps_blocks_apart_and_leaves_out_link_targets() {
    let doc = json!({"type": "doc", "content": [
        {"type": "heading", "content": [{"type": "text", "text": "Release"}]},
        {"type": "paragraph", "content": [
            {"type": "text", "text": "Target "},
            {"type": "text", "text": "release/candidate", "marks": [{"type": "code"}]},
            {"type": "hardBreak"},
            {"type": "text", "text": "here", "marks": [{"type": "link", "attrs": {"href": "https://x.test/release/old"}}]}]}]});
    assert_eq!(adf_text(&doc), "Release\nTarget release/candidate\nhere\n");
    assert_eq!(adf_text(&json!("plain text")), "plain text");
    assert_eq!(adf_text(&Value::Null), "");
}

// where the work would go ----------------------------------------------------------------------

#[tokio::test]
async fn test_a_rule_lists_the_main_repository_and_the_others_it_may_change() {
    let rules = vec![rule("customer portal", &["portal", "shared-api"], None)];
    let (h, jira) = harness(rules, vec![ticket("EX-7", Some("Customer Portal"), "The fee is wrong.")]).await;
    branches(&h, &["main"], &["main", "release/candidate"]);

    let found = preview(&h).await;

    let ticket = &found["tickets"][0];
    assert_eq!(ticket["problem"], Value::Null);
    assert_eq!(ticket["hasTask"], false);
    let target = |repository: &str, id: i64, slug: &str, project: &str| {
        json!({"repository": repository, "project": project, "projectId": id, "slug": slug,
            "projectRelativePath": null, "baseBranch": "main", "branchFrom": "default"})
    };
    let expected = [target("/portal", 1, "portal", "Portal"), target("/shared", 2, "shared-api", "Shared API")];
    assert_eq!(ticket["targets"], json!(expected));
    let calls = jira.calls.lock().unwrap();
    assert_eq!(calls.len(), 1, "a dry run only searches");
    assert_eq!(calls[0].0, "GET");
    assert!(calls[0].1.starts_with("https://jira.example.test/rest/api/3/search/jql?"), "{}", calls[0].1);
}

#[tokio::test]
async fn test_the_tickets_branch_wins_over_the_rules_which_wins_over_the_projects() {
    let rules = vec![rule("Testing", &["shared-api"], Some("release/candidate"))];
    let tickets = vec![
        ticket("EX-1", Some("Phase 2 - Portal Testing"), "Target the release/south branch."),
        ticket("EX-2", Some("Phase 2 - Portal Testing"), "No branch here."),
    ];
    let (h, _) = harness(rules, tickets).await;
    branches(&h, &["main"], &["main", "release/candidate", "release/south"]);

    let found = preview(&h).await;

    let chosen = |i: usize| {
        let target = &found["tickets"][i]["targets"][0];
        (target["baseBranch"].as_str().unwrap().to_string(), target["branchFrom"].as_str().unwrap().to_string())
    };
    assert_eq!(chosen(0), ("release/south".into(), "ticket".into()));
    assert_eq!(chosen(1), ("release/candidate".into(), "rule".into()));
}

#[tokio::test]
async fn test_a_ticket_that_names_no_branch_uses_main_even_if_the_project_has_no_default() {
    let rules = vec![rule("Portal", &["portal"], None)];
    let (h, _) = harness(rules, vec![ticket("EX-1", Some("Portal"), "The fee and/or total is wrong.")]).await;
    h.engine
        .db
        .session(|tx| tx.execute("UPDATE projects SET default_base_branch = NULL WHERE slug = 'portal'", []))
        .unwrap();
    branches(&h, &["main", "release/candidate"], &["main"]);

    let found = preview(&h).await;

    assert_eq!(found["tickets"][0]["problem"], Value::Null);
    assert_eq!(found["tickets"][0]["targets"][0]["baseBranch"], "main");
}

/// Falling back to main here would quietly ignore what the ticket asked for.
#[tokio::test]
async fn test_a_named_branch_that_does_not_exist_is_a_problem_not_main() {
    let rules = vec![rule("Portal", &["portal"], None), rule("Both", &["portal", "shared-api"], None)];
    let tickets = vec![
        ticket("EX-1", Some("Portal"), "Target the release/shared branch."),
        ticket("EX-2", Some("Both"), "Target the release/shared branch."),
    ];
    let (h, _) = harness(rules, tickets).await;
    branches(&h, &["main"], &["main", "release/shared"]);

    let found = preview(&h).await;

    let problem = "The ticket names the branch release/shared, which the rule's repositories do not have";
    assert_eq!(found["tickets"][0]["problem"], problem);
    // One of the two has it, so it is not a mistake: the other keeps its default.
    let targets = &found["tickets"][1]["targets"];
    assert_eq!((&targets[0]["baseBranch"], &targets[1]["baseBranch"]), (&json!("main"), &json!("release/shared")));
}

#[tokio::test]
async fn test_without_a_rule_the_ticket_must_name_a_branch_only_one_repository_has() {
    let tickets = vec![
        ticket("EX-1", Some("Reports"), "Target the release/candidate branch."),
        ticket("EX-2", Some("Reports"), "Target the main branch."),
        ticket("EX-3", Some("Reports"), "It is broken."),
        ticket("EX-4", None, "It is broken."),
    ];
    let (h, _) = harness(Vec::new(), tickets).await;
    branches(&h, &["main"], &["main", "release/candidate"]);

    let found = preview(&h).await;

    assert_eq!(found["tickets"][0]["targets"][0]["repository"], "/shared");
    assert_eq!(found["tickets"][0]["targets"][0]["project"], "Shared API");
    for (index, problem) in [
        (1, "No rule matches the epic \"Reports\", and the ticket could mean main in /portal or main in /shared"),
        (2, "No rule matches the epic \"Reports\", so the repository is not known"),
        (3, "The ticket has no epic, so the repository is not known"),
    ] {
        assert_eq!(found["tickets"][index]["problem"], problem);
        assert_eq!(found["tickets"][index]["targets"], json!([]));
    }
}

#[tokio::test]
async fn test_an_unclear_target_is_a_problem_never_a_guess() {
    let rules = vec![
        rule("Missing", &["gone"], None),
        rule("Typo", &["portal"], Some("release/typo")),
        rule("Portal", &["portal"], None),
    ];
    let tickets = vec![
        ticket("EX-1", Some("Missing"), ""),
        ticket("EX-2", Some("Typo"), ""),
        ticket("EX-3", Some("Portal"), "Merge release/a and release/b."),
    ];
    let (h, _) = harness(rules, tickets).await;
    branches(&h, &["main", "release/a", "release/b"], &["main"]);

    let found = preview(&h).await;

    for (index, problem) in [
        (0, "The rule for \"Missing\" uses project gone, which does not exist"),
        (1, "/portal has no branch release/typo"),
        (2, "The ticket names several branches: release/a, release/b"),
    ] {
        assert_eq!(found["tickets"][index]["problem"], problem);
        assert_eq!(found["tickets"][index]["targets"], json!([]));
    }
}

#[tokio::test]
async fn test_a_repository_that_cannot_be_read_blocks_choosing_by_branch() {
    let (h, _) = harness(Vec::new(), vec![ticket("EX-1", Some("Reports"), "Target the release/a branch.")]).await;
    let portal = json!({"path": "/portal", "root": "/portal", "branches": ["release/a"]});
    h.git.then("inspect_repository", Outcome::Ok(portal));
    h.git.then("inspect_repository", Outcome::Failed("Directory does not exist: /shared".into()));

    assert_eq!(preview(&h).await["tickets"][0]["problem"], "Directory does not exist: /shared");
}

#[tokio::test]
async fn test_a_ticket_with_a_task_already_is_marked() {
    let (h, _) = harness(Vec::new(), vec![ticket("TEST-1", None, "")]).await;
    branches(&h, &["main"], &["main"]);
    assert_eq!(preview(&h).await["tickets"][0]["hasTask"], true);
}

#[tokio::test]
async fn test_the_route_reports_a_jira_failure_and_a_missing_connection() {
    let (h, jira) = harness(Vec::new(), Vec::new()).await;
    *jira.replies.lock().unwrap() = VecDeque::from([(400, json!({"errorMessages": ["No status 'Todo'"]}))]);
    let (status, body) = h.route("GET", "/api/jira/autopilot/preview", None).await;
    assert_eq!((status, body["detail"].as_str().unwrap()), (502, "Jira request failed (400): No status 'Todo'"));

    h.configure(|config| config.jira.enabled = false);
    let (status, body) = h.route("GET", "/api/jira/autopilot/preview", None).await;
    assert_eq!((status, body["detail"].as_str().unwrap()), (400, "Connect AgentFlow to Jira in Settings first"));
}
