//! Which tickets Jira autopilot picks up, and the repository and base branch it uses for each. This
//! part only reads: no task is created and nothing is sent to Jira (see `autopilot` for the rest).
//! Rust only; the Python backend has just the `jira.autopilot` settings.
use super::{Engine, WorkflowError};
use crate::config::{JiraAutopilotConfig, JiraAutopilotRule};
use crate::db::{ProjectRow, table};
use crate::jira::{JiraError, adf_text};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

const MAX_TICKETS: usize = 50;
/// Used when neither the ticket, the rule nor the project names a base branch.
const DEFAULT_BRANCH: &str = "main";
/// Words that may stand between "branch" and its name, as in "branch from the `main`".
const FILLERS: [&str; 9] = ["from", "off", "of", "is", "to", "and", "target", "the", "named"];

/// A repository's branches, or why they could not be read.
type Branches = BTreeMap<String, Result<Vec<String>, String>>;

/// One repository a ticket's work goes to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    pub repository: String,
    pub project: Option<String>,
    pub project_id: Option<i64>,
    pub slug: Option<String>,
    pub project_relative_path: Option<String>,
    pub base_branch: String,
    /// `ticket`, `rule` or `default`: what named the base branch.
    pub branch_from: String,
}

/// A matching ticket. One whose repository or branch is unclear has a `problem` and no targets.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ticket {
    pub key: String,
    pub summary: Option<String>,
    status: Value,
    issue_type: Value,
    epic: Option<String>,
    rule: Option<String>,
    pub has_task: bool,
    pub targets: Vec<Target>,
    pub problem: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Matches {
    jql: String,
    more: bool,
    pub tickets: Vec<Ticket>,
}

/// `names` as a JQL list of quoted strings.
pub(super) fn jql_list(names: &[String]) -> String {
    let quote = |name: &String| format!("\"{}\"", name.replace('\\', "\\\\").replace('"', "\\\""));
    names.iter().map(quote).collect::<Vec<_>>().join(", ")
}

/// The JQL for the tickets autopilot picks up. Status, type and label names are quoted.
pub fn pickup_jql(settings: &JiraAutopilotConfig) -> String {
    let mut jql = format!(
        "assignee = currentUser() AND sprint in openSprints() AND status in ({}) AND issuetype in ({})",
        jql_list(&settings.statuses),
        jql_list(&settings.issue_types)
    );
    if let Some(label) = skip_label(settings) {
        // `labels != x` alone would leave out tickets with no labels at all.
        jql.push_str(&format!(" AND (labels is EMPTY OR labels != {label})"));
    }
    jql + " ORDER BY Rank ASC"
}

/// The quoted name of the label that keeps autopilot away, when there is one.
pub(super) fn skip_label(settings: &JiraAutopilotConfig) -> Option<String> {
    settings.skip_label.clone().filter(|label| !label.trim().is_empty()).map(|label| jql_list(&[label]))
}

/// Each word of `text` that could be a branch name, and whether the word "branch" is next to it.
/// Links are ignored.
fn branch_words(text: &str) -> Vec<(&str, bool)> {
    let words: Vec<&str> = text
        .split_whitespace()
        .filter(|word| !word.contains("://"))
        .flat_map(|word| word.split(|c: char| !(c.is_alphanumeric() || "._/-".contains(c))))
        .map(|word| word.trim_matches(['.', '/', '-']))
        .map(|word| word.strip_prefix("origin/").unwrap_or(word))
        .filter(|word| !word.is_empty())
        .collect();
    let is_branch = |word: &str| ["branch", "branches"].contains(&word.to_lowercase().as_str());
    let beside = |index: usize| {
        let before = words[..index].iter().rev().find(|w| !FILLERS.contains(&w.to_lowercase().as_str()));
        words.get(index + 1).is_some_and(|w| is_branch(w)) || before.is_some_and(|w| is_branch(w))
    };
    words.iter().enumerate().map(|(index, word)| (*word, beside(index))).collect()
}

/// The branches of `known` that `text` names: any containing "/", or a plain one next to the word
/// "branch" (so "the main menu" does not name `main`).
pub fn stated_branches(text: &str, known: &[String]) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for (word, beside) in branch_words(text) {
        let Some(branch) = known.iter().find(|branch| branch.eq_ignore_ascii_case(word)) else { continue };
        if (branch.contains('/') || beside) && !found.contains(branch) {
            found.push(branch.clone());
        }
    }
    found
}

/// A name with a "/" that `text` calls a branch and `known` lacks: mistyped, or not fetched yet.
fn unknown_branch<'a>(text: &'a str, known: &[String]) -> Option<&'a str> {
    let exists = |word: &str| known.iter().any(|branch| branch.eq_ignore_ascii_case(word));
    branch_words(text).into_iter().find(|(word, beside)| *beside && word.contains('/') && !exists(word)).map(|(w, _)| w)
}

/// The first rule whose `epic` text is part of the ticket's epic name, ignoring case.
fn rule_for<'a>(rules: &'a [JiraAutopilotRule], epic: Option<&str>) -> Option<&'a JiraAutopilotRule> {
    let epic = epic?.to_lowercase();
    rules.iter().find(|rule| epic.contains(&rule.epic.trim().to_lowercase()))
}

fn known<'a>(branches: &'a Branches, repository: &str) -> Result<&'a [String], String> {
    match branches.get(repository) {
        Some(Ok(names)) => Ok(names),
        Some(Err(problem)) => Err(problem.clone()),
        None => Err(format!("{repository} was not read")),
    }
}

fn target(repository: &str, project: Option<&ProjectRow>, branch: &str, from: &str) -> Target {
    Target {
        repository: repository.into(),
        project: project.map(|p| p.name.clone()),
        project_id: project.map(|p| p.id),
        slug: project.map(|p| p.slug.clone()),
        project_relative_path: project.and_then(|p| p.default_project_relative_path.clone()),
        base_branch: branch.into(),
        branch_from: from.into(),
    }
}

/// One target per project of the rule, the main one first. The ticket's own branch wins over the
/// rule's, which wins over the project's default, which is `main` when not set.
fn rule_targets(
    rule: &JiraAutopilotRule,
    text: &str,
    projects: &[ProjectRow],
    branches: &Branches,
) -> Result<Vec<Target>, String> {
    let mut targets = Vec::new();
    let mut all_known = Vec::new();
    for slug in &rule.projects {
        let project = projects
            .iter()
            .find(|p| p.slug == *slug)
            .ok_or_else(|| format!("The rule for \"{}\" uses project {slug}, which does not exist", rule.epic))?;
        let repository = project
            .default_repository_path
            .as_deref()
            .ok_or_else(|| format!("Project {} has no default repository", project.name))?;
        let known = known(branches, repository)?;
        let stated = stated_branches(text, known);
        let default = project.default_base_branch.as_deref().unwrap_or(DEFAULT_BRANCH);
        let (branch, from) = match (stated.as_slice(), rule.base_branch.as_deref()) {
            ([only], _) => (only.as_str(), "ticket"),
            ([_, _, ..], _) => return Err(format!("The ticket names several branches: {}", stated.join(", "))),
            ([], Some(branch)) => (branch, "rule"),
            ([], None) => (default, "default"),
        };
        if !known.iter().any(|name| name == branch) {
            return Err(format!("{repository} has no branch {branch}"));
        }
        targets.push(target(repository, Some(project), branch, from));
        all_known.extend_from_slice(known);
    }
    if let Some(branch) = unknown_branch(text, &all_known) {
        return Err(format!("The ticket names the branch {branch}, which the rule's repositories do not have"));
    }
    Ok(targets)
}

/// Without a rule, the ticket must name one branch that only one repository has.
fn stated_target(
    epic: Option<&str>,
    text: &str,
    projects: &[ProjectRow],
    branches: &Branches,
) -> Result<Vec<Target>, String> {
    let mut found = Vec::new();
    for (repository, names) in branches {
        // An unreadable repository might have the branch too, so no choice is safe.
        let names = names.as_ref().map_err(Clone::clone)?;
        found.extend(stated_branches(text, names).into_iter().map(|branch| (repository, branch)));
    }
    let no_rule = match epic {
        Some(epic) => format!("No rule matches the epic \"{epic}\""),
        None => "The ticket has no epic".into(),
    };
    match found.as_slice() {
        [] => Err(format!("{no_rule}, so the repository is not known")),
        [(repository, branch)] => {
            let mut using = projects.iter().filter(|p| p.default_repository_path.as_deref() == Some(repository));
            let project = using.next().filter(|_| using.next().is_none());
            Ok(vec![target(repository, project, branch, "ticket")])
        }
        several => {
            let names = several.iter().map(|(repository, branch)| format!("{branch} in {repository}"));
            Err(format!("{no_rule}, and the ticket could mean {}", names.collect::<Vec<_>>().join(" or ")))
        }
    }
}

impl Engine {
    /// What autopilot would pick up now, for the Settings page.
    pub async fn autopilot_preview(&self) -> Result<Value, WorkflowError> {
        serde_json::to_value(self.matching_tickets().await?).map_err(|e| WorkflowError::new(e.to_string(), 500))
    }

    /// The tickets that match now, in the sprint's order, and where each one's work goes.
    pub(super) async fn matching_tickets(&self) -> Result<Matches, WorkflowError> {
        let settings = self.config().jira.autopilot.clone();
        let jql = pickup_jql(&settings);
        let (issues, more) =
            self.search_tickets(&jql, "summary,status,issuetype,parent,description", MAX_TICKETS).await?;
        let (projects, task_keys) = self.db.session(|tx| -> Result<_, WorkflowError> {
            let projects: Vec<ProjectRow> = table::select(tx, "WHERE archived_at IS NULL ORDER BY id", [])?;
            let mut statement = tx.prepare("SELECT jira_key FROM tasks")?;
            let keys = statement.query_map([], |row| row.get(0))?.collect::<rusqlite::Result<Vec<String>>>()?;
            Ok((projects, keys))
        })?;
        let mut branches = Branches::new();
        for repository in projects.iter().filter_map(|p| p.default_repository_path.clone()) {
            if !issues.is_empty() && !branches.contains_key(&repository) {
                let found = self.git.inspect_repository(&repository).await;
                branches.insert(repository, found.map(|info| info.branches).map_err(|e| e.to_string()));
            }
        }
        let tickets = issues.iter().filter_map(|issue| {
            let key = issue["key"].as_str()?.to_string();
            let fields = &issue["fields"];
            let epic = fields["parent"]["fields"]["summary"].as_str();
            let text = adf_text(&fields["description"]);
            let rule = rule_for(&settings.rules, epic);
            let resolved = match rule {
                Some(rule) => rule_targets(rule, &text, &projects, &branches),
                None => stated_target(epic, &text, &projects, &branches),
            };
            let (targets, problem) = match resolved {
                Ok(targets) => (targets, None),
                Err(problem) => (Vec::new(), Some(problem)),
            };
            Some(Ticket {
                has_task: task_keys.contains(&key),
                key,
                summary: fields["summary"].as_str().map(String::from),
                status: fields["status"]["name"].clone(),
                issue_type: fields["issuetype"]["name"].clone(),
                epic: epic.map(String::from),
                rule: rule.map(|r| r.epic.clone()),
                targets,
                problem,
            })
        });
        Ok(Matches { jql, more, tickets: tickets.collect() })
    }

    /// Search Jira with the configured connection.
    pub(super) async fn search_tickets(
        &self,
        jql: &str,
        fields: &str,
        max: usize,
    ) -> Result<(Vec<Value>, bool), WorkflowError> {
        let failed = |error: JiraError| WorkflowError::new(error.to_string(), 502);
        let service = self
            .jira_service()
            .map_err(failed)?
            .ok_or_else(|| WorkflowError::bad_request("Connect AgentFlow to Jira in Settings first"))?;
        service.search_jql(jql, fields, max).await.map_err(failed)
    }
}
