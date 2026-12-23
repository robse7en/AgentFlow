# Configuration

## `config.json`

When running from this source checkout, AgentFlow uses (and creates on first launch) the `config.json` in
the AgentFlow folder. An existing `~/.agentflow/config.json` from an older install is still used while the
AgentFlow folder has none; installed copies without a source checkout always use it. A complete
example is in [`config.example.json`](../config.example.json). Configuration is validated with Pydantic;
an invalid file makes the backend refuse to start (and *Reload Configuration* in the UI reports the error).

A new config written by `agentflow setup` or on first launch keeps the database, task files and worktrees
in `data/.agentflow` inside the AgentFlow folder (e.g. `D:\AgentFlow\data\.agentflow`, ignored by git).
Relative paths in `app` and `workspace` are relative to the AgentFlow folder, not to where AgentFlow was
started, so the data moves with the folder. An existing config keeps its paths, and one that leaves
them out still uses `~/.agentflow`. Installed copies without a source checkout also default to `~/.agentflow`.

To write it interactively, run `agentflow setup` (same `--config` option). It checks the prerequisites,
lets you pick the harnesses and assigns the five agent roles to them, optionally signs in to Jira, and
optionally sets up Slack. Each prompt is prefilled from the existing file, and pressing Enter keeps the value, so
re-running it changes only what you change. It validates the result, keeps the previous file as `config.json.bak`,
writes the new one, offers to add the Jira MCP to each harness (see [MCP prerequisites](installation.md#mcp-prerequisites-important)), and then runs
`agentflow doctor`. Before the doctor run it also offers to trust the AgentFlow folder in Claude Code
(`hasTrustDialogAccepted` in `~/.claude.json`), Codex (`[projects.'<folder>']` in `config.toml`) and Copilot
(`trustedFolders` in `config.json`), following `CODEX_HOME`/`COPILOT_HOME` in a harness's `env`. It only
touches CLIs that are already set up, and leaves existing entries (even untrusted ones) as they are. When a tool is missing it offers to install it (see [Installing AgentFlow](installation.md#guided-recommended)). It also points each Claude Code,
Codex and Copilot harness at its bundled usage collector (`scripts/usage_<type>.py`) when `usageCommand`
is unset. `agentflow doctor` warns about a Claude Code, Codex or Copilot harness without one.

Override the location with `AGENTFLOW_CONFIG=<file>` or set `AGENTFLOW_HOME=<dir>` to use
`<dir>/config.json`. The command line also accepts `agentflow --config <file>`.

```jsonc
{
  "app":       { "dataDirectory": "data/.agentflow", "databasePath": "data/.agentflow/agentflow.db" },
  "server":    { "host": "127.0.0.1", "port": 8765 },          // local only by default
  "workspace": { "worktreeDirectory": "data/.agentflow/worktrees", "taskDirectory": "data/.agentflow/tasks", "branchPrefix": "" },
  "workflow":  { "maxReviewIterations": 5, "defaultExecutionMode": "manual",
                 "requireRequirementsApproval": true, "requireFinalApproval": true, "commitCheckpoints": true },
  "zellij":    { "command": "zellij", "sessionPrefix": "agentflow-", "webClientEnabled": false,
                 "webClientBaseUrl": "http://127.0.0.1:8082", "shell": null,
                 "headlessCols": 200, "headlessRows": 50,                    // Windows: agent pane size
                 "useInDesktop": false },                                    // desktop app: zellij instead of built-in terminals
  "jira":      { "enabled": true, "baseUrl": "https://yourcompany.atlassian.net",
                 "email": "you@yourcompany.com" },  // the token is kept elsewhere, see the Jira section below
  "github":    { "prSync": true, "pollIntervalSeconds": 120, "command": "gh", "hosts": ["github.com"] },
  "harnesses": { "claude": {...}, "codex": {...}, "copilot": {...}, "my-agent": { "type": "generic-cli", ... } },
  "agents":    { "architect": { "harness": "claude", "model": null, "reasoning": "high" }, "implementer": {...},
                 "codeReviewer": {...}, "securityReviewer": {...} }
}
```

An empty `branchPrefix` uses the Jira key itself as the branch name; set a value such as `agent/` to add a prefix.

On Windows, `"server": { "runAsAdministrator": true }` makes `start.sh` restart itself as administrator
(a UAC prompt each launch). Worktree cleanup can then close processes running as administrator that
hold a worktree, such as a shell or agent in an elevated terminal. Everything the backend launches,
including agents and their tools, then runs as administrator too. Off by default.

Task creation can recover a missing, unlocked worktree registration at the requested task path.
Recovery removes only that stale registration, using Git without force or repository-wide pruning;
branch references and commits are kept. If the requested branch already exists, AgentFlow selects the
first unused suffix (`<KEY>-1`, `<KEY>-2`, and so on) and records that actual name on the task.
Locked registrations, untracked detached commits, and existing directories still require inspection.

## Harnesses

`command` may be a bare name (resolved on `PATH`) or an absolute path such as `C:/Users/me/.local/bin/claude.exe`.
Each harness accepts `args`, `env`, and — for `generic-cli` — `modelArgument`, `reasoningArgument`,
`promptArgument` (`"positional"` or a flag such as `-i`) and `reasoningMap` (AgentFlow's `low|medium|high` →
the harness' own vocabulary). Built-in adapters:

| type | model flag | reasoning | resume |
|---|---|---|---|
| `claude` | `--model` | `--effort low/medium/high` | `--session-id` recorded at start, `--resume` |
| `codex` | `--model` | `-c model_reasoning_effort="…"` | exact recorded session ID only; otherwise fresh |
| `copilot` | `--model` | `--effort` | exact recorded session ID only; otherwise fresh |
| `generic-cli` | configurable | configurable | none |

Model names are never hard-coded: `model: null` means "the harness' own default".

## Precedence

```
built-in defaults → config.json → task-level overrides (New Task form) → node-level override (Configure)
```

Every node run records the exact harness/model/reasoning it used (`runs/<role>/<nn>/config.json` and the DB).

## AgentFlow's own Jira REST integration (optional)

Jira is optional. With `jira.enabled` false (the default), AgentFlow starts normally and you create
local tasks from a prompt; you can still enter a Jira key by hand and let the Architect read the ticket
through its Jira MCP. To turn the integration on, open **Settings → Jira**, fill in the site, email and
token, choose **Test connection**, and save; it applies at once. `agentflow setup` asks for the same
settings. Once `jira.enabled` is true, the backend refuses to start (and *Reload Configuration* refuses
a file) until `jira.baseUrl` and a token are set; `start.sh` runs the wizard first in that case. Jira Cloud
also needs `jira.email`; Server/Data Center uses a personal access token with no email. For
development and tests only, start with `agentflow --skip-jira-check` (or `AGENTFLOW_SKIP_JIRA_CHECK=1`),
which also covers `--reload` and config reloads. Startup only checks that the settings are present;
`agentflow doctor` signs in for real.

With it, AgentFlow itself, rather than the harness, talks to Jira for two things:

- **Search when creating a task** — the New Task form gets a type-ahead search box (Jira's own
  `issue/picker` endpoint) instead of requiring you to know the exact key.
- **The ticket synced to disk before every Architect run** — at task creation and again before
  discovery, each revision and final verification, so the Architect never plans from a stale
  snapshot. Under the task's `context/` directory:
  - `attachments/` — every attachment, downloaded once (later syncs fetch only what's new);
    attachments deleted from the ticket move to `attachments-removed/`.
  - `jira-issue.md` — summary, description and comments as plain text, with each embedded
    screenshot or video replaced by an inline marker such as `[image: attachments/60578-….png]`, so
    the Architect sees which screenshot illustrates which step.
  - `frames/<id>/` — keyframes (scene changes, or evenly spaced for a static recording; up to
    `jira.maxFramesPerVideo`, default 20) extracted with **ffmpeg** from each video attachment, since
    agents can view images but not video. Needs `ffmpeg`/`ffprobe` on PATH (or `jira.ffmpegPath`);
    without them, videos are still downloaded and the task log says why there are no frames.
    Extraction shares one `jira.frameExtractionTimeoutSeconds` budget (default 120) per sync, so a
    ticket with many videos never holds up a launch for long; any left over are done next sync.
  - `jira-manifest.json` — what was synced, skipped or removed, and what's new since the last run.

  The prompt lists all of this and flags attachments new since the Architect's last run. A file over
  `jira.maxAttachmentBytes`, beyond `jira.maxAttachments`, or failing to download is skipped and
  listed (with the reason) rather than stopping the rest. The whole sync is best-effort and
  non-fatal: a task still gets created and the Architect still starts if Jira is unreachable, and it
  falls back to its MCP. Set `jira.fetchComments` to `false` to leave comments to the MCP.
- **Optional: auto-transition the ticket when you click Run on the Architect.** Set
  `jira.autoTransitionStatus` (e.g. `"In Progress"`) and it fires the moment you start discovery,
  only when the ticket's current status is in `jira.autoTransitionFromStatuses` (default `["To Do"]`)
  — so it won't touch a ticket someone's already moved elsewhere. It never blocks or fails the run:
  the Architect always starts, and a Jira problem just logs a warning on the task.
- **On by default: move the ticket to "In Code Review" when its pull request is created.** When a task
  becomes PR Created (you click *Mark PR created*, or GitHub PR sync finds the PR), AgentFlow moves
  the ticket to `jira.prCreatedTransitionStatus` (default `"In Code Review"`; `null` turns it off)
  from any status in `jira.prCreatedTransitionFromStatuses` (default `["*"]`, any status; list names
  such as `["In Progress"]` to narrow it). A PR first seen already merged doesn't move the ticket.
  It runs after the PR status is saved, so it never blocks or undoes it. Each outcome goes on the
  task's events, including a warning when the ticket's workflow has no transition to that status.
  `"*"` works in `autoTransitionFromStatuses` too.

Jira Cloud uses Basic auth (`email` + an API token from *Jira Settings → Security → API tokens*);
for Server/Data Center, leave `email` unset and put a Personal Access Token in `apiToken` (sent as a
Bearer token instead). The token is only ever read by the backend — it is never sent to the browser
UI or to any harness.

### Jira autopilot (desktop app only)

Autopilot starts tasks for the bugs assigned to you in the current sprint. They have no requirements approval: the
Architect asks when something is unclear, and the work continues once that is answered. Final approval is yours, and you open the pull request, unless you also turn on
[draft pull requests](#draft-pull-requests). It is off until you turn it on in **Settings → Jira autopilot**, and it
only works while the desktop app is open.

**Check now** on the same page is a dry run: it lists the tickets autopilot would pick up, and the repository and
base branch it would use. It creates no task and changes nothing in Jira.

What autopilot does:

- It looks at Jira every two minutes and starts tickets in the sprint's order, up to two tasks at a time. A task that
  waits for an approval or an answer does not count; one that failed does, until you deal with it.
- It starts each ticket once. If the task could not be created, or you deleted it, the ticket stays listed in Settings
  with **Allow again**. A ticket you already made a task for is left alone, and so are that task's approvals.
- The Architect asks you its questions in AgentFlow, like any agent, and waits for your answers. If it finishes with
  questions still open, autopilot sends it back to ask them, or posts them on Jira
  ([Questions for the reporter](#questions-for-the-reporter)). After `workflow.maxRequirementsRevisions` rounds with
  questions still open, the task is handed back to you at the requirements approval.
- If the rule lists more repositories and the Architect says the ticket needs them, each gets a linked task named after
  the ticket and the project (`ABC-123-SHARED-API`), once the first task's requirements are approved. A task you
  took over gets none.
- It hands a task back to you when its ticket is closed, gets the `skipLabel` or is no longer assigned to you.
  **Take over from autopilot** in the task's menu does the same. Turning autopilot off stops all of the above; agents
  already running finish their stage.

#### Questions for the reporter

With **Ask the reporter on Jira** on in **Settings → Jira autopilot** (off by default), questions only the ticket's
reporter can answer go to them on Jira:

- AgentFlow posts them as one comment on the ticket. It is posted in your name and says that AgentFlow wrote it. The
  questions are written by an agent and nobody checks them first.
- The task waits without a running agent and makes room for another one. Autopilot looks for a reply every two minutes.
- Only replies from the reporter and from you count, once they have been left alone for three minutes. All of them go to
  the Architect, which updates its plan and may ask again.
- Nothing is posted on a ticket you reported yourself, or when Jira can't say who reported it. Those questions come to
  you in AgentFlow. AgentFlow checks who reported a ticket when it starts it.
- If the comment is deleted on Jira, the task is handed back to you. Nothing reminds the reporter.
- It needs Jira Cloud and an account that may comment on the ticket.

#### Draft pull requests

Another switch in **Settings → Jira autopilot**, off by default, lets autopilot finish the task: it gives the final
approval, pushes the branch and opens a **draft** pull request into the task's base branch. Nobody looks at the change
before that, so your review of the draft is the first one.

These stop it, and the final approval is yours as usual:

- Failing tests, unless the code reviewer ran every one of them on the base commit and saw it fail there too.
- Verification commands (`workflow.verificationCommands`) that failed or did not run on the reviewed commit.
- High overall, security or regression risk, blocking findings, open questions, or an incomplete assessment.
- Commits made after the review, or requirements that changed after they were approved.

Smaller doubts do not stop it. The pull request lists them first, under **Check first**: failures that are not new, no
verification commands configured, missing test results, requirements the final check could not confirm, open
uncertainty, uncommitted files left in the worktree (they are not pushed), and a ticket edited after its plan was
approved. The rest of the text is the summary, tests, risk, assumptions and plan. It is written by agents and posted as
you; `@names` in it notify nobody.

- **Your ticket moves when you mark the draft ready for review**, not when the draft appears. If the ticket has tasks in
  several repositories, it moves when the last of their pull requests is ready. This is `jira.prCreatedTransitionStatus`
  as for any other task, and it also applies to pull requests you open yourself for autopilot's tasks.
- With several repositories, each pull request names the others and says which to merge first: the linked ones before the
  main one. AgentFlow does not enforce that order.
- It opens a draft once. If that fails, for example because the repository does not allow drafts, the task is handed back
  to you as **Ready for PR**. It never opens a pull request as ready for review.
- If you approve a task yourself, or undo **PR Created**, opening its pull request is yours too.
- It needs [GitHub PR sync](#github-pr-sync), which is how AgentFlow sees that you marked a draft ready, and a `gh` login
  that may open pull requests.

#### What its agents can reach

Nobody checks a ticket before its agents run, so they work with less access, for as long as the task exists:

- They run without any MCP servers, so not Jira, Confluence, GitHub or Slack, and can't start cloud agents that
  have them. The Architect works from the copy of the ticket, comments and attachments that AgentFlow makes; linked
  pages and tickets are not included.
- Commands starting with `gh` or `git push` are refused. These rules match the command as typed. They stop ordinary
  use, not an agent set on getting around them, and agents still run as you.
- Only Claude Code can be limited like this. Autopilot can't be turned on while a stage uses another harness or one
  with `--mcp-config` in its `args`, and a task set to one later fails to start that stage. The Python web backend
  can't limit its agents either, so it refuses to start them.

It looks for tickets assigned to you in an open sprint. The rest is set in `config.json`:

```json
"autopilot": {
  "enabled": false,
  "askReporter": false,
  "draftPullRequests": false,
  "statuses": ["To Do"],
  "issueTypes": ["Bug"],
  "skipLabel": "no-agentflow",
  "rules": [
    { "epic": "Customer Portal", "projects": ["portal", "shared-api"] },
    { "epic": "Testing", "projects": ["main-app"], "baseBranch": "release/candidate" }
  ]
}
```

- `skipLabel`: tickets with this label are left alone. `null` turns it off.
- `rules`: the first rule whose `epic` text is part of the ticket's epic name is used, ignoring case. `projects` are
  AgentFlow project slugs (the end of the project's address in AgentFlow). The first is where the work belongs; any
  others are repositories the ticket may also need to change.
- **Base branch:** a branch the ticket's description names comes first, then the rule's `baseBranch`, then the
  project's default, or `main` if it has none. A name counts if it has a `/` (`release/candidate`) or is next to the
  word "branch" (`the main branch`), and the repository has that branch. If the ticket names a branch that none of
  the rule's repositories have, autopilot does not start it. Run `git fetch` if the branch is new.
- **No matching rule:** the ticket must name a branch that only one of your projects' repositories has.
- **Anything unclear** is not started. **Check now** says what is missing.

Epic names come from Jira Cloud's parent field, so on Server/Data Center rules don't match. AgentFlow 1.2.8 and
earlier refuse a `config.json` that contains `autopilot`, 1.2.9 refuses `draftPullRequests` in it, and 1.2.10
and earlier refuse `askReporter`: remove it before going back to one.

### Where the token is kept

On Windows, Settings, `agentflow setup` and the desktop app's first-run setup keep the token in Windows
Credential Manager, not in `config.json`. The entry is `AgentFlow/Jira/<path of config.json>`, so each
instance has its own.

- The token is saved for one site. Changing `jira.baseUrl` to another host, in Settings or by hand, needs
  a token for that host; the saved one is never sent there.
- Moving or renaming the folder that holds `config.json`, or using the file on another computer, needs the
  token entered again. Until then, with Jira enabled, the desktop app opens its setup page instead of
  starting, and the web version refuses to start and says the token is missing.
- A `jira.apiToken` in `config.json` still works and is used first. Saving in Settings moves it to
  Credential Manager. Existing `config.json*.bak` files are not changed and may still hold an old token.
- To remove the token, delete the entry in Credential Manager (*Windows Credentials → Generic
  Credentials*). Uninstalling AgentFlow does not remove it.
- AgentFlow versions that don't have **Settings → Jira** can't read it: put the token back in
  `jira.apiToken` before going back to one.

This keeps the token out of files, backups and copies of the folder. It does not hide it from other
programs running as you, and agents run as you.

On macOS and Linux the token stays in `config.json`.

## GitHub PR sync

AgentFlow tracks each task's pull request on GitHub, so you don't have to paste the PR URL or click
**Mark merged**. It's on by default. It needs the [GitHub CLI](https://cli.github.com) on `PATH` and logged in:

```
gh auth login        # once; AgentFlow uses whatever account gh is logged in as
gh auth status       # should show "Logged in to github.com"
```

**What it does.** It runs once when the backend starts, then every `github.pollIntervalSeconds`, and only
looks at tasks in **Ready for PR** or **PR Created**:

| Task is | AgentFlow asks GitHub | When GitHub shows | The task becomes |
|---|---|---|---|
| Ready for PR | PRs whose head is the task's branch, in the repo `origin` points at (`gh pr list --head <branch>`) | an open PR | **PR Created**, with the PR's URL and creation time |
| | | an already merged PR | **Merged** straight away |
| PR Created | the PR on record, including a URL you typed in (`gh pr view <url>`) | merged | **Merged**, with GitHub's merge time |
| | | closed without merging | unchanged, with a note in the status message (cleared if the PR is reopened) |

A task never moves backwards on its own. PRs from forks are ignored. PRs opened *before* the task was
created are ignored too, so a reused branch name can't pick up an old merged PR. If a branch has more
than one PR, the newest open one wins, then the newest merged one.

**Polling, not webhooks.** AgentFlow listens on loopback only, so GitHub can't send it webhooks. It asks
GitHub instead, so a new PR or merge shows up within one poll interval (about 2 minutes by default; 30
seconds at the minimum). Changes to the `github` settings take effect on *Reload Configuration*, with no
restart. PR sync only reads from GitHub. It never pushes, opens, comments on or merges PRs.

**How to tell it worked.** The task's event log shows *Detected the pull request on GitHub* or
*Detected the pull request merge on GitHub*, and the status message reads *Merged on GitHub…* rather
than *Merged…*. The PR panel on the task page also says when AgentFlow will pick up the next step.

**Manual buttons and Undo.** **Mark PR created** and **Mark merged** still work, for PRs anywhere.
**Undo** on either status *pauses* sync for that task, so AgentFlow doesn't re-apply what you just undid.
The task page shows the pause. Marking the PR yourself turns sync back on for that task.

| Setting (`github.*`) | Default | Meaning |
|---|---|---|
| `prSync` | `true` | Set to `false` to turn sync off entirely. |
| `pollIntervalSeconds` | `120` | Time between checks (30–3600). |
| `command` | `"gh"` | GitHub CLI executable, or an absolute path to it. |
| `hosts` | `["github.com"]` | Only remotes and PR URLs on these hosts are checked; add your GitHub Enterprise host here. |

`gh` runs with AgentFlow's reduced environment, plus `GH_TOKEN`, `GITHUB_TOKEN`, `GH_ENTERPRISE_TOKEN`,
`GITHUB_ENTERPRISE_TOKEN`, `GH_HOST` and `GH_CONFIG_DIR` when those are set. Keyring logins from
`gh auth login` work as they are.

## Slack

AgentFlow can DM you in Slack when a task needs you. From Slack you can answer agent questions and
check tasks (`list`, `status`, `digest`). If you allow them, you can also create or start tasks, and
ask about a task in plain words (`slack.ask`).
It is off by default. See [slack.md](slack.md) for setup and every setting.

`slack.details` controls what Slack may post about a task, and what the `ask` model is given. Each
section is opted in separately:

| Section | What is shared |
|---|---|
| `requirements`, `findings`, `errors`, `cost`, `activity` | Requirement excerpts, open review findings, errors, spend and recent events |
| `pr` | The task's pull request URL, when it was created and merged, and whether PR sync is paused |
| `ticket` | The Jira ticket as AgentFlow last synced it: description excerpt and latest three comments |

With `"details": ["pr", "ticket"]`, `details KEY pr` and `details KEY ticket` post those sections. You
can also ask "has JR-9's PR merged?" or "what did the last Jira comment on JR-9 ask for?". Answers come
from AgentFlow's copy (the ticket is synced at task creation and before each Architect run), not live
GitHub or Jira. PRs and tickets that aren't AgentFlow tasks are not visible. Enabling `ticket` copies
Jira text into your Slack history. Slack settings take effect after a backend restart.

## Cleaning up worktrees

Completed tasks keep their worktrees. Once the task is **Merged** (by PR sync or by hand), use
**Clean up worktree** to remove the checkout. Close agent panes first. Cleanup checks the managed task path, registered
branch, final reviewed commit, active runs and panes, and local changes (including untracked and ignored
files).

The task branch must still be at the final reviewed commit, or at the head commit of the PR as GitHub
merged it. The second case covers commits added after final review, such as fixes for PR feedback: once
they're in the merged PR, nothing unmerged is lost. PR sync records that merged head when it detects the
merge. For a task you marked Merged by hand, it looks the head up on the next poll, as long as the PR URL
is a GitHub link and the worktree still exists. A branch with commits beyond the merged PR stays blocked.

If the branch passes but the directory can't be deleted (on Windows, typically a terminal or agent you
started inside the worktree yourself, outside the task's Zellij session), cleanup kills every process
whose working directory is inside the worktree and tries once more, without asking. The task log names
each process it killed. Git removes only the unlocked, clean worktree, without force; the branch and task artifacts remain.
An unsuccessful safety check leaves cleanup blocked with an explanation. A completed cleanup can be retried.

## Zellij

Nothing special is needed beyond having `zellij` on `PATH` (or `zellij.command` pointing at it). AgentFlow creates a
**detached** session per task and adds tabs (`Tests`, `Shell`, then `Architect`, `Implementer`, `Code Review`,
`Security` as agents start). Each agent tab runs a generated launcher script (`runs/<role>/<nn>/launch.ps1|.sh`) that
sets `AGENTFLOW_*` environment variables, starts the harness in the worktree (or the project directory inside it),
and reports the process exit code back when the harness ends.

"View pane" opens a live, read-only view of the selected agent pane inside AgentFlow. The task-level "View Zellij in
AgentFlow" button opens the current active pane. This view uses `zellij subscribe` and does not start Zellij's web
server. The terminal drawer's *Open window* button (Windows) opens an interactive window on that agent's tab; you can
also attach manually when you need a full interactive Zellij session:

```
zellij attach agentflow-JR-1234
```

**Windows runs sessions headless.** No console window opens for a task. Each session gets one hidden `zellij attach`
client, because Zellij can only lay out a new tab against an attached client's viewport; its size
(`zellij.headlessCols` × `zellij.headlessRows`, default 200×50) is the size every agent pane gets. A window opened with
*Open window* is maximized so it never shrinks a tab below that size. If the backend restarts, the hidden clients keep
running and are reused.

If you separately run the Zellij web client (`zellij web`), set `zellij.webClientEnabled: true`; the task page then
shows its session URL. This is optional and is separate from AgentFlow's embedded read-only view. Do **not** start the
backend from inside a zellij pane you care about: it scrubs `ZELLIJ_*` variables from child processes, but keeping it
in its own terminal is simplest.
