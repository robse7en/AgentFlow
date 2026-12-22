use agentflow_core::{
    config::GitHubConfig,
    github::{DraftPullRequest, GitHubCli, GitHubSource},
};
use serde_json::json;
#[tokio::test]
async fn test_cli_reports_missing_or_logged_out_gh_as_unavailable() {
    let settings = GitHubConfig { command: "nonexistent-agentflow-fixture-gh".into(), ..Default::default() };
    assert!(GitHubCli::call(&settings, &["pr", "list"]).await.unwrap_err().unavailable);
}
#[cfg(windows)]
#[tokio::test]
async fn test_cli_lists_same_repo_prs_only_and_disables_prompts() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("gh.cmd");
    let log = dir.path().join("argv.txt");
    let row = json!({"url":"https://github.com/acme/repo/pull/7","state":"OPEN","createdAt":"2026-10-04T00:00:00Z","mergedAt":null,"isCrossRepository":false,"headRefOid":"abcdef"});
    let mut fork = row.clone();
    fork["isCrossRepository"] = json!(true);
    std::fs::write(&path,format!("@echo off\r\necho %* > \"{}\"\r\nif not \"%GH_PROMPT_DISABLED%\"==\"1\" exit /b 9\r\nif not \"%GH_NO_UPDATE_NOTIFIER%\"==\"1\" exit /b 9\r\necho {}\r\n",log.display(),json!([row,fork]))).unwrap();
    let settings = GitHubConfig { command: path.to_string_lossy().into(), ..Default::default() };
    let prs = GitHubCli.pull_requests_for_branch(&settings, "github.com/acme/repo", "agent/TEST-1").await.unwrap();
    assert_eq!(prs.len(), 1);
    assert_eq!(prs[0].head_sha.as_deref(), Some("abcdef"));
    let args = std::fs::read_to_string(log).unwrap();
    assert!(args.contains("--state all"));
    assert!(args.contains("--limit 20"));
    assert!(args.contains("--head agent/TEST-1"));
}
#[cfg(windows)]
#[tokio::test]
async fn test_cli_reports_other_failures_per_lookup() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("gh.cmd");
    let settings = GitHubConfig { command: path.to_string_lossy().into(), ..Default::default() };
    for code in [4, 1] {
        std::fs::write(&path, format!("@echo off\r\necho fixture-secret 1>&2\r\nexit /b {code}\r\n")).unwrap();
        let error = GitHubCli::call(&settings, &["pr", "list"]).await.unwrap_err();
        assert_eq!(error.unavailable, code == 4);
        assert!(!error.message.contains("fixture-secret"));
    }
}

/// Autopilot moves the ticket when this turns false, so both lookups must ask for it.
#[cfg(windows)]
#[tokio::test]
async fn test_cli_knows_a_draft_from_a_ready_pr() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("gh.cmd");
    let log = dir.path().join("argv.txt");
    let settings = GitHubConfig { command: path.to_string_lossy().into(), ..Default::default() };
    let url = "https://github.com/acme/repo/pull/7";
    for (answered, draft) in [(json!(true), true), (json!(false), false), (json!(null), true)] {
        let row = json!({"url": url, "state": "OPEN", "createdAt": "2026-10-04T00:00:00Z", "isDraft": answered});
        let answers = |body: serde_json::Value| {
            std::fs::write(&path, format!("@echo off\r\necho %* > \"{}\"\r\necho {body}\r\n", log.display())).unwrap()
        };
        let asked = || std::fs::read_to_string(&log).unwrap().contains("isDraft");

        answers(row.clone());
        assert_eq!(GitHubCli.pull_request(&settings, url).await.unwrap().is_draft, draft);
        assert!(asked());
        answers(json!([row]));
        let listed =
            GitHubCli.pull_requests_for_branch(&settings, "github.com/acme/repo", "agent/TEST-1").await.unwrap();
        assert_eq!(listed[0].is_draft, draft);
        assert!(asked());
    }
}

/// A pull request opened as ready would ask people to review what nobody has looked at.
#[cfg(windows)]
#[tokio::test]
async fn test_cli_only_ever_opens_drafts() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("gh.cmd");
    let log = dir.path().join("argv.txt");
    let body = dir.path().join("body.md");
    let url = "https://github.com/acme/repo/pull/7";
    let script = |last: &str| format!("@echo off\r\necho %* > \"{}\"\r\necho Creating\r\n{last}\r\n", log.display());
    let settings = GitHubConfig { command: path.to_string_lossy().into(), ..Default::default() };
    let create = async || {
        let (base, branch) = ("release/next", "agent/TEST-1");
        let draft =
            DraftPullRequest { repo: "github.com/acme/repo", base, branch, title: "TEST-1: Fix it", body_file: &body };
        GitHubCli.create_draft(&settings, draft).await
    };

    std::fs::write(&path, script(&format!("echo {url}"))).unwrap();
    assert_eq!(create().await.unwrap(), url);
    let args = std::fs::read_to_string(&log).unwrap();
    for part in
        ["pr create --draft", "--repo github.com/acme/repo", "--base release/next", "--head agent/TEST-1", "body.md"]
    {
        assert!(args.contains(part), "{part}: {args}");
    }

    std::fs::write(&path, script("exit /b 1")).unwrap();
    assert!(create().await.is_err());
    std::fs::write(&path, script("exit /b 0")).unwrap();
    assert!(create().await.is_err(), "no address means it is not known to exist");
}

#[cfg(windows)]
#[tokio::test]
async fn test_cli_reads_the_pr_head_commit() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("gh.cmd");
    std::fs::write(&path,format!("@echo off\r\necho {}\r\n",json!({"url":"https://github.com/acme/repo/pull/7","state":"MERGED","createdAt":"2026-10-04T00:00:00Z","mergedAt":"2026-10-04T01:00:00Z","headRefOid":"abcdef"}))).unwrap();
    let settings = GitHubConfig { command: path.to_string_lossy().into(), ..Default::default() };
    assert_eq!(
        GitHubCli.pull_request(&settings, "https://github.com/acme/repo/pull/7").await.unwrap().head_sha.as_deref(),
        Some("abcdef")
    );
}
