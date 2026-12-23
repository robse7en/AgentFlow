BEGIN TRANSACTION;
CREATE TABLE agent_access (
	id VARCHAR(36) NOT NULL, 
	task_id INTEGER NOT NULL, 
	run_id INTEGER NOT NULL, 
	role VARCHAR(64) NOT NULL, 
	token_hash VARCHAR(64) NOT NULL, 
	PRIMARY KEY (id), 
	FOREIGN KEY(task_id) REFERENCES tasks (id), 
	UNIQUE (run_id), 
	FOREIGN KEY(run_id) REFERENCES node_runs (id), 
	UNIQUE (token_hash)
);
INSERT INTO "agent_access" VALUES('597d086c-ca4b-4e09-b48c-48b1496d3061',1,1,'architect','b381035b2650c3e2c0ae898817c834b9a92965c1d79c440c4557498a6a0147af');
INSERT INTO "agent_access" VALUES('62ece843-c3d0-4651-956f-22bb4486ffee',1,2,'implementer','e6a83c19c2d4703d7e31e6ca73f073e4f6a607235990237286cfb10648217bd6');
INSERT INTO "agent_access" VALUES('52bbce6c-45ca-4bd9-9265-b6b8d427d3de',1,3,'code_reviewer','40912648c2796a5eed41c3e5a0bec99040fe1aa0cddd076b3b3c66ebb0889f7d');
INSERT INTO "agent_access" VALUES('ffe9e625-c8b4-4ae7-baeb-d19109e9aa9c',1,4,'security_reviewer','9c2b28f64c01186b20d24dc8f7d83236cab2b37383126e3c7e63139a9a7e1e98');
INSERT INTO "agent_access" VALUES('0c239949-8d08-46b4-ba6f-113199e3a72a',1,5,'implementer','fe4e9ceaa80d5c80a8236ae5d91bfd3fe5c05779e058a79d0b7bad8a2f1aced2');
INSERT INTO "agent_access" VALUES('525d1c4e-2d46-4452-91d1-d632cd84c123',1,6,'code_reviewer','8eb958dc85004be17b7e3fdc647a2cf909439fd53ee316aeb3a10a0a789aad13');
INSERT INTO "agent_access" VALUES('e6218bf3-4e12-4fa0-859b-6b02b8ea36c7',1,7,'security_reviewer','c08eee14557314b818d818b1f98921e324260fc8645212d1f7cf6daea2eb0443');
INSERT INTO "agent_access" VALUES('cf5230bc-f917-4108-b534-6586f17255c9',1,8,'architect','e5082e89d71d555b3249620f084f1da2e5bf3836a2b915b81f8f028c61a5fc18');
CREATE TABLE agent_questions (
	id INTEGER NOT NULL, 
	uid VARCHAR(36) NOT NULL, 
	task_id INTEGER NOT NULL, 
	node_run_id INTEGER, 
	role VARCHAR(64) NOT NULL, 
	message TEXT NOT NULL, 
	choices JSON NOT NULL, 
	answered BOOLEAN NOT NULL, 
	answer TEXT, 
	created_at DATETIME NOT NULL, 
	answered_at DATETIME, 
	decision JSON, 
	PRIMARY KEY (id), 
	FOREIGN KEY(task_id) REFERENCES tasks (id)
);
INSERT INTO "agent_questions" VALUES(1,'f1f314d0-23ea-4da2-891e-60618113ff05',1,1,'architect','Stub question: should this apply to all tenants?','[]',1,'Yes, all tenants','2026-12-23 00:44:02.949048','2026-12-23 00:44:03.433716','null');
INSERT INTO "agent_questions" VALUES(2,'00000000-0000-4000-8000-000000000002',1,NULL,'architect','Which cleanup — ünïcode?','["Soft-delete", "Hard-delete"]',0,NULL,'2026-10-25 09:00:00.000000',NULL,'{"context": "312 own invoices \u00b7 \u00fcn\u00efcode", "risk": "high", "choices": [{"label": "Soft-delete", "recommended": true, "followUp": {"message": "Purge when?", "choices": [{"label": "Later", "detail": "Nightly job"}, {"label": "Never", "note": "Legal asked.", "source": "docs/privacy.md"}]}}, {"label": "Hard-delete", "warning": "Breaks history"}]}');
CREATE TABLE agent_sessions (
	id INTEGER NOT NULL, 
	task_id INTEGER NOT NULL, 
	role VARCHAR(64) NOT NULL, 
	harness VARCHAR(64) NOT NULL, 
	model VARCHAR(128), 
	reasoning VARCHAR(32), 
	zellij_tab_name VARCHAR(128) NOT NULL, 
	zellij_tab_id INTEGER, 
	zellij_pane_id VARCHAR(32), 
	harness_session_id VARCHAR(128), 
	status VARCHAR(32) NOT NULL, 
	screen_state VARCHAR(16), 
	screen_state_at DATETIME, 
	current_run_id INTEGER, 
	started_at DATETIME NOT NULL, 
	ended_at DATETIME, 
	PRIMARY KEY (id), 
	FOREIGN KEY(task_id) REFERENCES tasks (id)
);
INSERT INTO "agent_sessions" VALUES(1,1,'architect','stub',NULL,'high','Architect',3,'terminal_3',NULL,'stopped','unknown','2026-12-23 00:44:02.268634',1,'2026-12-23 00:44:01.858815','2026-12-23 00:44:18.962641');
INSERT INTO "agent_sessions" VALUES(2,1,'implementer','stub',NULL,'high','Implementer',4,'terminal_4',NULL,'stopped','unknown','2026-12-23 00:44:04.944127',2,'2026-12-23 00:44:04.406076','2026-12-23 00:44:10.199297');
INSERT INTO "agent_sessions" VALUES(3,1,'code_reviewer','stub',NULL,'high','Code Review',5,'terminal_5',NULL,'stopped','unknown','2026-12-23 00:44:06.272218',3,'2026-12-23 00:44:05.691068','2026-12-23 00:44:12.869734');
INSERT INTO "agent_sessions" VALUES(4,1,'security_reviewer','stub',NULL,'high','Security',6,'terminal_6',NULL,'stopped','unknown','2026-12-23 00:44:06.911038',4,'2026-12-23 00:44:06.254570','2026-12-23 00:44:14.932362');
INSERT INTO "agent_sessions" VALUES(5,1,'implementer','stub',NULL,'high','Implementer',7,'terminal_7',NULL,'running','unknown','2026-12-23 00:44:10.826380',5,'2026-12-23 00:44:10.241005',NULL);
INSERT INTO "agent_sessions" VALUES(6,1,'code_reviewer','stub',NULL,'high','Code Review',8,'terminal_8',NULL,'running','unknown','2026-12-23 00:44:13.483030',6,'2026-12-23 00:44:12.895736',NULL);
INSERT INTO "agent_sessions" VALUES(7,1,'security_reviewer','stub',NULL,'high','Security',9,'terminal_9',NULL,'running','unknown','2026-12-23 00:44:15.583527',7,'2026-12-23 00:44:14.958364',NULL);
INSERT INTO "agent_sessions" VALUES(8,1,'architect','stub',NULL,'high','Architect',10,'terminal_10',NULL,'running','unknown','2026-12-23 00:44:19.565977',8,'2026-12-23 00:44:18.988231',NULL);
CREATE TABLE autopilot_tasks (
	uid VARCHAR(36) NOT NULL, 
	task_id INTEGER NOT NULL, 
	ticket_key VARCHAR(64) NOT NULL, 
	released_at DATETIME, 
	ticket_digest VARCHAR(64), 
	approved_sha VARCHAR(64), 
	pr_ready_at DATETIME, 
	reporter_question JSON, 
	PRIMARY KEY (uid), 
	UNIQUE (task_id), 
	FOREIGN KEY(task_id) REFERENCES tasks (id) ON DELETE CASCADE
);
INSERT INTO "autopilot_tasks" VALUES('00000000-0000-4000-8000-000000000003',1,'EX-1','2026-12-22 09:00:00.000000',NULL,NULL,NULL,NULL);
CREATE TABLE autopilot_tickets (
	ticket_key VARCHAR(64) NOT NULL, 
	state VARCHAR(16) NOT NULL, 
	problem TEXT, 
	targets JSON NOT NULL, 
	linked JSON, 
	created_at DATETIME NOT NULL, 
	updated_at DATETIME NOT NULL, 
	other_reporter BOOLEAN NOT NULL, 
	PRIMARY KEY (ticket_key)
);
INSERT INTO "autopilot_tickets" VALUES('EX-1','STARTED',NULL,'[{"repository": "/r \u2014 \u00fcn\u00efcode", "baseBranch": "main"}]','[]','2026-12-22 09:00:00.000000','2026-12-22 09:00:00.000000',0);
CREATE TABLE chat_threads (
	id INTEGER NOT NULL, 
	task_id INTEGER NOT NULL, 
	platform VARCHAR(32) NOT NULL, 
	channel VARCHAR(64), 
	thread_id VARCHAR(64), 
	title TEXT, 
	notified JSON NOT NULL, 
	updated_at DATETIME NOT NULL, 
	PRIMARY KEY (id), 
	UNIQUE (task_id, platform), 
	FOREIGN KEY(task_id) REFERENCES tasks (id)
);
INSERT INTO "chat_threads" VALUES(1,1,'slack','D123','1727.0001','Ticket — ünïcode','{"WAITING_FOR_USER:architect": "1727.0002"}','2026-09-30 12:10:00.123456');
CREATE TABLE deleted_run_spend (
	id INTEGER NOT NULL, 
	jira_key VARCHAR(64) NOT NULL, 
	run_id INTEGER NOT NULL, 
	charged_at DATETIME NOT NULL, 
	billing_mode VARCHAR(16) NOT NULL, 
	cost_usd FLOAT, 
	PRIMARY KEY (id)
);
INSERT INTO "deleted_run_spend" VALUES(1,'GONE-1',99,'2026-09-30 12:00:00.000000','metered',0.42);
INSERT INTO "deleted_run_spend" VALUES(2,'GONE-1',100,'2026-09-30 12:05:00.000000','unknown',NULL);
CREATE TABLE implementation_work_items (
	uid VARCHAR(36) NOT NULL, 
	task_id INTEGER NOT NULL, 
	node_id INTEGER NOT NULL, 
	plan_key VARCHAR(64) NOT NULL, 
	brief TEXT NOT NULL, 
	owned_paths JSON NOT NULL, 
	acceptance_criteria JSON NOT NULL, 
	dependencies JSON NOT NULL, 
	worktree_path TEXT NOT NULL, 
	branch_name TEXT NOT NULL, 
	base_sha VARCHAR(64) NOT NULL, 
	prepared BOOLEAN NOT NULL, 
	PRIMARY KEY (uid), 
	FOREIGN KEY(task_id) REFERENCES tasks (id), 
	UNIQUE (node_id), 
	FOREIGN KEY(node_id) REFERENCES workflow_nodes (id)
);
INSERT INTO "implementation_work_items" VALUES('00000000-0000-4000-8000-000000000001',1,3,'api','Add the endpoint','["src/api/"]','["200 on GET"]','[]','/w/api','agent/X-api','aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa',0);
CREATE TABLE node_runs (
	id INTEGER NOT NULL, 
	task_id INTEGER NOT NULL, 
	node_id INTEGER NOT NULL, 
	run_number INTEGER NOT NULL, 
	iteration INTEGER NOT NULL, 
	state VARCHAR(32) NOT NULL, 
	harness VARCHAR(64), 
	model VARCHAR(128), 
	reasoning VARCHAR(32), 
	run_dir TEXT, 
	prompt_path TEXT, 
	result_path TEXT, 
	expected_sha VARCHAR(64), 
	result JSON, 
	exit_code INTEGER, 
	error TEXT, 
	started_at DATETIME NOT NULL, 
	completed_at DATETIME, 
	PRIMARY KEY (id), 
	FOREIGN KEY(task_id) REFERENCES tasks (id), 
	FOREIGN KEY(node_id) REFERENCES workflow_nodes (id)
);
INSERT INTO "node_runs" VALUES(1,1,1,1,1,'COMPLETED','stub',NULL,'high','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\architect\01','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\architect\01\prompt.md','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\architect\01\result.json',NULL,'{"status": "completed", "summary": "Stub discovery complete", "complexity": "Low", "affectedComponents": ["STUB_NOTES.md"], "assumptions": [], "risks": [], "openQuestions": []}',NULL,NULL,'2026-12-23 00:44:01.832530','2026-12-23 00:44:04.165765');
INSERT INTO "node_runs" VALUES(2,1,3,1,1,'COMPLETED','stub',NULL,'high','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\implementer\01','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\implementer\01\prompt.md','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\implementer\01\result.json',NULL,'{"status": "completed", "summary": "Stub implementation: appended to STUB_NOTES.md", "filesChanged": ["STUB_NOTES.md"], "tests": {"executed": 1, "passed": 1, "failed": 0, "notes": null}, "assumptions": [], "knownIssues": [], "findingResponses": [], "checkpointSha": null}',NULL,NULL,'2026-12-23 00:44:04.384887','2026-12-23 00:44:05.615669');
INSERT INTO "node_runs" VALUES(3,1,4,1,1,'COMPLETED','stub',NULL,'high','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\code-review\01','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\code-review\01\prompt.md','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\code-review\01\result.json','779416763791b001cf1a023e88df17e7a2169521','{"status": "completed", "reviewedSha": "779416763791b001cf1a023e88df17e7a2169521", "verdict": "changes_required", "summary": "Stub review", "findings": [{"id": "CODE-001", "severity": "medium", "blocking": true, "file": "STUB_NOTES.md", "line": 1, "title": "Stub finding iteration 1", "description": "Canned finding", "recommendation": "Fix it"}]}',NULL,NULL,'2026-12-23 00:44:05.666588','2026-12-23 00:44:06.895549');
INSERT INTO "node_runs" VALUES(4,1,5,1,1,'COMPLETED','stub',NULL,'high','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\security-review\01','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\security-review\01\prompt.md','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\security-review\01\result.json','779416763791b001cf1a023e88df17e7a2169521','{"status": "completed", "reviewedSha": "779416763791b001cf1a023e88df17e7a2169521", "verdict": "changes_required", "summary": "Stub review", "findings": [{"id": "SEC-001", "severity": "medium", "blocking": true, "file": "STUB_NOTES.md", "line": 1, "title": "Stub finding iteration 1", "description": "Canned finding", "recommendation": "Fix it"}]}',NULL,NULL,'2026-12-23 00:44:06.230677','2026-12-23 00:44:08.766535');
INSERT INTO "node_runs" VALUES(5,1,3,2,2,'COMPLETED','stub',NULL,'high','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\implementer\02','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\implementer\02\prompt.md','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\implementer\02\result.json','779416763791b001cf1a023e88df17e7a2169521','{"status": "completed", "summary": "Stub implementation: appended to STUB_NOTES.md", "filesChanged": ["STUB_NOTES.md"], "tests": {"executed": 1, "passed": 1, "failed": 0, "notes": null}, "assumptions": [], "knownIssues": [], "findingResponses": [{"id": "CODE-001", "action": "fixed", "rationale": "Stub: appended a new line to STUB_NOTES.md"}, {"id": "SEC-001", "action": "fixed", "rationale": "Stub: appended a new line to STUB_NOTES.md"}], "checkpointSha": null}',NULL,NULL,'2026-12-23 00:44:10.215245','2026-12-23 00:44:11.393907');
INSERT INTO "node_runs" VALUES(6,1,4,2,2,'COMPLETED','stub',NULL,'high','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\code-review\02','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\code-review\02\prompt.md','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\code-review\02\result.json','f5a634c9091831d2ef8da33045d35460dc3265ee','{"status": "completed", "reviewedSha": "f5a634c9091831d2ef8da33045d35460dc3265ee", "verdict": "approved", "summary": "Stub review", "findings": [], "priorFindings": [{"id": "CODE-001", "status": "fixed", "evidence": "STUB_NOTES.md:1"}]}',NULL,NULL,'2026-12-23 00:44:12.871448','2026-12-23 00:44:15.560968');
INSERT INTO "node_runs" VALUES(7,1,5,2,2,'COMPLETED','stub',NULL,'high','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\security-review\02','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\security-review\02\prompt.md','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\security-review\02\result.json','f5a634c9091831d2ef8da33045d35460dc3265ee','{"status": "completed", "reviewedSha": "f5a634c9091831d2ef8da33045d35460dc3265ee", "verdict": "approved", "summary": "Stub review", "findings": [], "priorFindings": [{"id": "SEC-001", "status": "fixed", "evidence": "STUB_NOTES.md:1"}]}',NULL,NULL,'2026-12-23 00:44:14.934027','2026-12-23 00:44:17.465718');
INSERT INTO "node_runs" VALUES(8,1,7,1,2,'COMPLETED','stub',NULL,'high','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\architect\02','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\architect\02\prompt.md','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\architect\02\result.json','f5a634c9091831d2ef8da33045d35460dc3265ee','{"status": "completed", "taskSummary": "Stub task", "complexity": "Low", "complexityScore": 2, "originalScope": null, "implementationPerformed": null, "filesAffected": [], "keyFindings": [], "reviewFindings": null, "fixesMade": null, "testsPerformed": "One stub assertion passed; no live application tests.", "knownLimitations": [], "outstandingUncertainty": [], "regressionRisk": "LOW", "securityRisk": "LOW", "overallRisk": "LOW", "riskFactors": [], "humanReviewRecommendation": "LOW: normal PR review is sufficient", "requirementsVerified": true, "finalSha": "f5a634c9091831d2ef8da33045d35460dc3265ee", "reviewIterations": 2}',NULL,NULL,'2026-12-23 00:44:18.964168','2026-12-23 00:44:19.932524');
CREATE TABLE process_leases (
	id VARCHAR(36) NOT NULL, 
	session_id INTEGER NOT NULL, 
	launch_run_id INTEGER NOT NULL, 
	PRIMARY KEY (id), 
	UNIQUE (session_id), 
	FOREIGN KEY(session_id) REFERENCES agent_sessions (id), 
	UNIQUE (launch_run_id), 
	FOREIGN KEY(launch_run_id) REFERENCES node_runs (id)
);
INSERT INTO "process_leases" VALUES('34fc7e51-1c29-4c28-b295-27ad831db9cc',1,1);
INSERT INTO "process_leases" VALUES('144ab919-4d61-4522-9086-1bbc38bfb4d9',2,2);
INSERT INTO "process_leases" VALUES('6b86c976-032b-4346-8fef-db2d9c021061',3,3);
INSERT INTO "process_leases" VALUES('f56d5e34-0223-41af-9e67-d0de9f5d5814',4,4);
INSERT INTO "process_leases" VALUES('d29ee8ec-dc28-43e4-ad1c-9ea39bda4c16',5,5);
INSERT INTO "process_leases" VALUES('60e4d10d-c426-4f6f-88bc-79c7ad73e0db',6,6);
INSERT INTO "process_leases" VALUES('2609ba38-853c-41a6-8396-b7b3b067d810',7,7);
INSERT INTO "process_leases" VALUES('e436a82f-3e1f-4097-9abf-698a0ce1a0c5',8,8);
CREATE TABLE projects (
	id INTEGER NOT NULL, 
	slug VARCHAR(64) NOT NULL, 
	name VARCHAR(80) NOT NULL, 
	color VARCHAR(16) NOT NULL, 
	description TEXT, 
	default_repository_path TEXT, 
	default_project_relative_path TEXT, 
	default_base_branch VARCHAR(255), 
	agent_overrides JSON NOT NULL, 
	archived_at DATETIME, 
	created_at DATETIME NOT NULL, 
	updated_at DATETIME NOT NULL, 
	PRIMARY KEY (id), 
	UNIQUE (name)
);
INSERT INTO "projects" VALUES(1,'billing-app','Billing App — ünïcode','teal','Invoice pages','/r','src','main','{"implementer": {"harness": "codex"}}',NULL,'2026-10-22 09:00:00.000000','2026-10-22 09:00:00.654321');
CREATE TABLE requirements_approvals (
	uid VARCHAR(36) NOT NULL, 
	task_id INTEGER NOT NULL, 
	digest VARCHAR(64) NOT NULL, 
	documents JSON NOT NULL, 
	approved_at DATETIME NOT NULL, 
	PRIMARY KEY (uid), 
	UNIQUE (task_id), 
	FOREIGN KEY(task_id) REFERENCES tasks (id)
);
INSERT INTO "requirements_approvals" VALUES('56291b74-e9c2-41e6-b1ef-a1dbf4b8e233',1,'a37ef96d5a34327242b00d7dc0432737b6c0100b6aaef03f28b2c52bf8ee6b08','{"requirements": "# Requirements\n\n- Add STUB_NOTES.md describing the change.\n", "acceptanceCriteria": "# Acceptance criteria\n\n- STUB_NOTES.md exists.\n", "assumptions": "# Assumptions\n\n- None.\n", "implementationPlan": "# Plan\n\n1. Create STUB_NOTES.md.\n", "risks": "# Risks\n\n- None.\n"}','2026-12-23 00:44:04.306557');
CREATE TABLE review_findings (
	id INTEGER NOT NULL, 
	task_id INTEGER NOT NULL, 
	node_run_id INTEGER, 
	finding_id VARCHAR(32) NOT NULL, 
	type VARCHAR(32) NOT NULL, 
	iteration INTEGER NOT NULL, 
	reviewed_sha VARCHAR(64), 
	severity VARCHAR(16) NOT NULL, 
	blocking BOOLEAN NOT NULL, 
	file TEXT, 
	line INTEGER, 
	title TEXT NOT NULL, 
	description TEXT, 
	recommendation TEXT, 
	status VARCHAR(16) NOT NULL, 
	prior_finding_id INTEGER, 
	occurrence INTEGER NOT NULL, 
	resolution TEXT, 
	response VARCHAR(16), 
	response_note TEXT, 
	created_at DATETIME NOT NULL, 
	resolved_at DATETIME, 
	end_line INTEGER, 
	evidence TEXT, 
	PRIMARY KEY (id), 
	FOREIGN KEY(task_id) REFERENCES tasks (id)
);
INSERT INTO "review_findings" VALUES(1,1,3,'CODE-001','code-review',1,'779416763791b001cf1a023e88df17e7a2169521','medium',1,'STUB_NOTES.md',1,'Stub finding iteration 1','Canned finding','Fix it','resolved',NULL,1,'STUB_NOTES.md:1','fixed','Stub: appended a new line to STUB_NOTES.md','2026-12-23 00:44:06.897423','2026-12-23 00:44:15.560175',NULL,NULL);
INSERT INTO "review_findings" VALUES(2,1,4,'SEC-001','security-review',1,'779416763791b001cf1a023e88df17e7a2169521','medium',1,'STUB_NOTES.md',1,'Stub finding iteration 1','Canned finding','Fix it','resolved',NULL,1,'STUB_NOTES.md:1','fixed','Stub: appended a new line to STUB_NOTES.md','2026-12-23 00:44:08.767200','2026-12-23 00:44:17.464966',NULL,NULL);
CREATE TABLE run_evidence (
	uid VARCHAR(36) NOT NULL, 
	run_id INTEGER NOT NULL, 
	requirements_digest VARCHAR(64), 
	verification JSON, 
	usage JSON, 
	confirmed_model VARCHAR(128), 
	billing_mode VARCHAR(16) DEFAULT 'unknown' NOT NULL, 
	PRIMARY KEY (uid), 
	UNIQUE (run_id), 
	FOREIGN KEY(run_id) REFERENCES node_runs (id)
);
INSERT INTO "run_evidence" VALUES('98c6c119-f8a8-4bec-920d-22aecece8d28',1,NULL,NULL,NULL,NULL,'unknown');
INSERT INTO "run_evidence" VALUES('f86ba6b0-a4d5-4844-a63f-2a312fce1724',2,'a37ef96d5a34327242b00d7dc0432737b6c0100b6aaef03f28b2c52bf8ee6b08','{"sha": "779416763791b001cf1a023e88df17e7a2169521", "commands": [{"command": ["D:\\Dev\\AgentFlow\\backend\\.venv\\Scripts\\python.exe", "-c", "import subprocess, pathlib; root = subprocess.check_output([''git'', ''rev-parse'', ''--show-toplevel''], text=True).strip(); assert pathlib.Path(root, ''STUB_NOTES.md'').exists(), ''STUB_NOTES.md missing''"], "exitCode": 0, "output": ""}], "passed": true}',NULL,NULL,'unknown');
INSERT INTO "run_evidence" VALUES('ce47c79e-ba40-4f79-9046-b3d8596e02a0',3,'a37ef96d5a34327242b00d7dc0432737b6c0100b6aaef03f28b2c52bf8ee6b08',NULL,NULL,NULL,'unknown');
INSERT INTO "run_evidence" VALUES('7784e2d2-a888-49a5-a55a-973246e5c9e5',4,'a37ef96d5a34327242b00d7dc0432737b6c0100b6aaef03f28b2c52bf8ee6b08',NULL,NULL,NULL,'unknown');
INSERT INTO "run_evidence" VALUES('0397d7f0-7eed-4d30-aa4c-1e52620d7111',5,'a37ef96d5a34327242b00d7dc0432737b6c0100b6aaef03f28b2c52bf8ee6b08','{"sha": "f5a634c9091831d2ef8da33045d35460dc3265ee", "commands": [{"command": ["D:\\Dev\\AgentFlow\\backend\\.venv\\Scripts\\python.exe", "-c", "import subprocess, pathlib; root = subprocess.check_output([''git'', ''rev-parse'', ''--show-toplevel''], text=True).strip(); assert pathlib.Path(root, ''STUB_NOTES.md'').exists(), ''STUB_NOTES.md missing''"], "exitCode": 0, "output": ""}], "passed": true}',NULL,NULL,'unknown');
INSERT INTO "run_evidence" VALUES('bbae7909-727f-4fbf-8d11-bc1bf9e280ab',6,'a37ef96d5a34327242b00d7dc0432737b6c0100b6aaef03f28b2c52bf8ee6b08',NULL,NULL,NULL,'unknown');
INSERT INTO "run_evidence" VALUES('9803a913-a89d-4613-a42c-7a8e2e056416',7,'a37ef96d5a34327242b00d7dc0432737b6c0100b6aaef03f28b2c52bf8ee6b08',NULL,NULL,NULL,'unknown');
INSERT INTO "run_evidence" VALUES('3af6f8bd-39ee-4bfd-a8da-88118832cbbc',8,'a37ef96d5a34327242b00d7dc0432737b6c0100b6aaef03f28b2c52bf8ee6b08',NULL,NULL,NULL,'unknown');
CREATE TABLE run_heartbeats (
	uid VARCHAR(36) NOT NULL, 
	run_id INTEGER NOT NULL, 
	received_at DATETIME NOT NULL, 
	phase VARCHAR(32) NOT NULL, 
	PRIMARY KEY (uid), 
	UNIQUE (run_id), 
	FOREIGN KEY(run_id) REFERENCES node_runs (id) ON DELETE CASCADE
);
CREATE TABLE task_artifacts (
	id INTEGER NOT NULL, 
	task_id INTEGER NOT NULL, 
	node_run_id INTEGER, 
	kind VARCHAR(64) NOT NULL, 
	path TEXT NOT NULL, 
	created_at DATETIME NOT NULL, 
	PRIMARY KEY (id), 
	FOREIGN KEY(task_id) REFERENCES tasks (id)
);
INSERT INTO "task_artifacts" VALUES(1,1,1,'architect-prompt','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\architect\01\prompt.md','2026-12-23 00:44:01.850026');
INSERT INTO "task_artifacts" VALUES(2,1,1,'architect-result','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\architect\01\result.json','2026-12-23 00:44:04.166595');
INSERT INTO "task_artifacts" VALUES(3,1,2,'implementer-prompt','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\implementer\01\prompt.md','2026-12-23 00:44:04.398712');
INSERT INTO "task_artifacts" VALUES(4,1,2,'implementer-result','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\implementer\01\result.json','2026-12-23 00:44:05.394986');
INSERT INTO "task_artifacts" VALUES(5,1,3,'code_review-prompt','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\code-review\01\prompt.md','2026-12-23 00:44:05.683619');
INSERT INTO "task_artifacts" VALUES(6,1,4,'security_review-prompt','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\security-review\01\prompt.md','2026-12-23 00:44:06.246990');
INSERT INTO "task_artifacts" VALUES(7,1,3,'code_review-result','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\code-review\01\result.json','2026-12-23 00:44:06.892394');
INSERT INTO "task_artifacts" VALUES(8,1,3,'code-review','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\findings\review-01.json','2026-12-23 00:44:06.897875');
INSERT INTO "task_artifacts" VALUES(9,1,4,'security_review-result','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\security-review\01\result.json','2026-12-23 00:44:08.765183');
INSERT INTO "task_artifacts" VALUES(10,1,4,'security-review','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\findings\security-01.json','2026-12-23 00:44:08.767316');
INSERT INTO "task_artifacts" VALUES(11,1,NULL,'consolidated','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\findings\consolidated-01.json','2026-12-23 00:44:08.772123');
INSERT INTO "task_artifacts" VALUES(12,1,5,'implementer-prompt','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\implementer\02\prompt.md','2026-12-23 00:44:10.233791');
INSERT INTO "task_artifacts" VALUES(13,1,5,'implementer-result','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\implementer\02\result.json','2026-12-23 00:44:11.180225');
INSERT INTO "task_artifacts" VALUES(14,1,6,'code_review-prompt','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\code-review\02\prompt.md','2026-12-23 00:44:12.887922');
INSERT INTO "task_artifacts" VALUES(15,1,7,'security_review-prompt','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\security-review\02\prompt.md','2026-12-23 00:44:14.950166');
INSERT INTO "task_artifacts" VALUES(16,1,6,'code_review-result','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\code-review\02\result.json','2026-12-23 00:44:15.558812');
INSERT INTO "task_artifacts" VALUES(17,1,6,'code-review','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\findings\review-02.json','2026-12-23 00:44:15.561948');
INSERT INTO "task_artifacts" VALUES(18,1,7,'security_review-result','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\security-review\02\result.json','2026-12-23 00:44:17.463871');
INSERT INTO "task_artifacts" VALUES(19,1,7,'security-review','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\findings\security-02.json','2026-12-23 00:44:17.466546');
INSERT INTO "task_artifacts" VALUES(20,1,NULL,'consolidated','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\findings\consolidated-02.json','2026-12-23 00:44:17.470134');
INSERT INTO "task_artifacts" VALUES(21,1,8,'final_architect-prompt','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\architect\02\prompt.md','2026-12-23 00:44:18.980834');
INSERT INTO "task_artifacts" VALUES(22,1,8,'final_architect-result','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\runs\architect\02\result.json','2026-12-23 00:44:19.933456');
INSERT INTO "task_artifacts" VALUES(23,1,8,'final-assessment','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837\final\assessment.json','2026-12-23 00:44:19.933459');
CREATE TABLE tasks (
	id INTEGER NOT NULL, 
	jira_key VARCHAR(64) NOT NULL, 
	api_budget_usd FLOAT, 
	jira_title TEXT, 
	repository_path TEXT NOT NULL, 
	repository_root TEXT NOT NULL, 
	project_relative_path TEXT, 
	base_branch VARCHAR(255) NOT NULL, 
	branch_name VARCHAR(255) NOT NULL, 
	worktree_path TEXT NOT NULL, 
	zellij_session_name VARCHAR(255) NOT NULL, 
	task_dir TEXT NOT NULL, 
	additional_context TEXT, 
	status VARCHAR(32) NOT NULL, 
	status_message TEXT, 
	review_iteration INTEGER NOT NULL, 
	max_review_iterations INTEGER NOT NULL, 
	max_requirements_revisions INTEGER NOT NULL, 
	current_sha VARCHAR(64), 
	pr_url TEXT, 
	pr_created_at DATETIME, 
	merged_at DATETIME, 
	pr_sync_paused BOOLEAN DEFAULT '0' NOT NULL, 
	merged_head_sha VARCHAR(64), 
	pr_base_branch VARCHAR(255), 
	archived_at DATETIME, 
	project_id INTEGER, 
	agent_overrides JSON NOT NULL, 
	created_at DATETIME NOT NULL, 
	updated_at DATETIME NOT NULL, 
	PRIMARY KEY (id), 
	FOREIGN KEY(project_id) REFERENCES projects (id)
);
INSERT INTO "tasks" VALUES(1,'FLOW-F34837',NULL,NULL,'C:\Users\dev\AppData\Local\Temp\pytest-of-dev\pytest-1279\repo0\repo','C:\Users\dev\AppData\Local\Temp\pytest-of-dev\pytest-1279\repo0\repo','src','main','agent/FLOW-F34837','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\worktrees\FLOW-F34837','agentflow-FLOW-F34837','C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\home\tasks\FLOW-F34837','Contract test context','READY_FOR_PR','Ready for PR. Push branch agent/FLOW-F34837 and open the pull request.',2,3,3,'f5a634c9091831d2ef8da33045d35460dc3265ee',NULL,NULL,NULL,0,NULL,NULL,NULL,1,'{}','2026-12-23 00:44:00.457783','2026-12-23 00:44:20.218580');
CREATE TABLE workflow_events (
	id INTEGER NOT NULL, 
	task_id INTEGER NOT NULL, 
	timestamp DATETIME NOT NULL, 
	level VARCHAR(16) NOT NULL, 
	node_key VARCHAR(64), 
	message TEXT NOT NULL, 
	data JSON, 
	PRIMARY KEY (id), 
	FOREIGN KEY(task_id) REFERENCES tasks (id)
);
INSERT INTO "workflow_events" VALUES(1,1,'2026-12-23 00:44:01.729408','info',NULL,'Task created','{"repository": "C:\\Users\\dev\\AppData\\Local\\Temp\\pytest-of-dev\\pytest-1279\\repo0\\repo", "baseBranch": "main"}');
INSERT INTO "workflow_events" VALUES(2,1,'2026-12-23 00:44:01.729411','info',NULL,'Worktree created: C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\worktrees\FLOW-F34837 on branch agent/FLOW-F34837','null');
INSERT INTO "workflow_events" VALUES(3,1,'2026-12-23 00:44:01.729412','info',NULL,'Zellij session created: agentflow-FLOW-F34837','null');
INSERT INTO "workflow_events" VALUES(4,1,'2026-12-23 00:44:01.859999','info','architect','Architect → RUNNING: Launching agent','null');
INSERT INTO "workflow_events" VALUES(5,1,'2026-12-23 00:44:02.217820','info','architect','Architect started: stub in zellij tab ''Architect'' (cwd C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\worktrees\FLOW-F34837\src)','{"harness": "stub", "requestedModel": null}');
INSERT INTO "workflow_events" VALUES(6,1,'2026-12-23 00:44:02.217823','info','architect','Architect → RUNNING: Run #1 (stub)','null');
INSERT INTO "workflow_events" VALUES(7,1,'2026-12-23 00:44:02.949351','info','architect','Architect → WAITING_FOR_USER: Input required','null');
INSERT INTO "workflow_events" VALUES(8,1,'2026-12-23 00:44:02.949353','warning','architect','Architect asked: Stub question: should this apply to all tenants?','null');
INSERT INTO "workflow_events" VALUES(9,1,'2026-12-23 00:44:03.436274','info','architect','Architect → RUNNING: All replies sent; agent resumed','null');
INSERT INTO "workflow_events" VALUES(10,1,'2026-12-23 00:44:03.436277','info','architect','Human replied to question f1f314d0-23ea-4da2-891e-60618113ff05','null');
INSERT INTO "workflow_events" VALUES(11,1,'2026-12-23 00:44:04.166835','info','architect','Architect → COMPLETED: Stub discovery complete','null');
INSERT INTO "workflow_events" VALUES(12,1,'2026-12-23 00:44:04.166837','info','requirements_gate','Requirements Approval → WAITING_FOR_APPROVAL: Review requirements and approve','null');
INSERT INTO "workflow_events" VALUES(13,1,'2026-12-23 00:44:04.307355','info','requirements_gate','Requirements Approval → COMPLETED: Requirements approved','null');
INSERT INTO "workflow_events" VALUES(14,1,'2026-12-23 00:44:04.307357','info',NULL,'Requirements approved','null');
INSERT INTO "workflow_events" VALUES(15,1,'2026-12-23 00:44:04.307357','info','implementer','Implementer → READY','null');
INSERT INTO "workflow_events" VALUES(16,1,'2026-12-23 00:44:04.406668','info','implementer','Implementer → RUNNING: Launching agent','null');
INSERT INTO "workflow_events" VALUES(17,1,'2026-12-23 00:44:04.886879','info','implementer','Implementer started: stub in zellij tab ''Implementer'' (cwd C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\worktrees\FLOW-F34837\src)','{"harness": "stub", "requestedModel": null}');
INSERT INTO "workflow_events" VALUES(18,1,'2026-12-23 00:44:04.886882','info','implementer','Implementer → RUNNING: Run #1 (stub)','null');
INSERT INTO "workflow_events" VALUES(19,1,'2026-12-23 00:44:05.617053','info','implementer','Implementer → COMPLETED: Stub implementation: appended to STUB_NOTES.md','null');
INSERT INTO "workflow_events" VALUES(20,1,'2026-12-23 00:44:05.617055','info','implementer','Checkpoint SHA 7794167637 (committed)','{"sha": "779416763791b001cf1a023e88df17e7a2169521"}');
INSERT INTO "workflow_events" VALUES(21,1,'2026-12-23 00:44:05.617056','info','code_review','Code Review → READY','null');
INSERT INTO "workflow_events" VALUES(22,1,'2026-12-23 00:44:05.617057','info','security_review','Security Review → READY','null');
INSERT INTO "workflow_events" VALUES(23,1,'2026-12-23 00:44:05.691700','info','code_review','Code Review → RUNNING: Launching agent','null');
INSERT INTO "workflow_events" VALUES(24,1,'2026-12-23 00:44:06.181066','info','code_review','Code Review started: stub in zellij tab ''Code Review'' (cwd C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\worktrees\FLOW-F34837\src)','{"harness": "stub", "requestedModel": null}');
INSERT INTO "workflow_events" VALUES(25,1,'2026-12-23 00:44:06.181068','info','code_review','Code Review → RUNNING: Run #1 (stub)','null');
INSERT INTO "workflow_events" VALUES(26,1,'2026-12-23 00:44:06.255190','info','security_review','Security Review → RUNNING: Launching agent','null');
INSERT INTO "workflow_events" VALUES(27,1,'2026-12-23 00:44:06.859505','info','security_review','Security Review started: stub in zellij tab ''Security'' (cwd C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\worktrees\FLOW-F34837\src)','{"harness": "stub", "requestedModel": null}');
INSERT INTO "workflow_events" VALUES(28,1,'2026-12-23 00:44:06.859508','info','security_review','Security Review → RUNNING: Run #1 (stub)','null');
INSERT INTO "workflow_events" VALUES(29,1,'2026-12-23 00:44:06.898041','info','code_review','Code Review → COMPLETED: 1 finding(s), 1 blocking — changes_required','null');
INSERT INTO "workflow_events" VALUES(30,1,'2026-12-23 00:44:08.767484','info','security_review','Security Review → COMPLETED: 1 finding(s), 1 blocking — changes_required','null');
INSERT INTO "workflow_events" VALUES(31,1,'2026-12-23 00:44:08.767486','info','consolidate','Consolidate Findings → READY','null');
INSERT INTO "workflow_events" VALUES(32,1,'2026-12-23 00:44:08.767487','info','consolidate','Consolidate Findings → RUNNING','null');
INSERT INTO "workflow_events" VALUES(33,1,'2026-12-23 00:44:08.772286','info','consolidate','Consolidate Findings → COMPLETED: Iteration 1: 2 blocking finding(s) → Implementer fixes','null');
INSERT INTO "workflow_events" VALUES(34,1,'2026-12-23 00:44:08.772288','info','implementer','Implementer → READY: Fix 2 finding(s) from iteration 1','null');
INSERT INTO "workflow_events" VALUES(35,1,'2026-12-23 00:44:10.241589','info','implementer','Implementer → RUNNING: Launching agent','null');
INSERT INTO "workflow_events" VALUES(36,1,'2026-12-23 00:44:10.771997','info','implementer','Implementer started: stub in zellij tab ''Implementer'' (cwd C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\worktrees\FLOW-F34837\src)','{"harness": "stub", "requestedModel": null}');
INSERT INTO "workflow_events" VALUES(37,1,'2026-12-23 00:44:10.772000','info','implementer','Implementer → RUNNING: Run #2 (stub)','null');
INSERT INTO "workflow_events" VALUES(38,1,'2026-12-23 00:44:11.398034','info','implementer','Implementer → COMPLETED: Stub implementation: appended to STUB_NOTES.md','null');
INSERT INTO "workflow_events" VALUES(39,1,'2026-12-23 00:44:11.398036','info','implementer','Checkpoint SHA f5a634c909 (committed)','{"sha": "f5a634c9091831d2ef8da33045d35460dc3265ee"}');
INSERT INTO "workflow_events" VALUES(40,1,'2026-12-23 00:44:11.398037','info','code_review','Code Review → READY','null');
INSERT INTO "workflow_events" VALUES(41,1,'2026-12-23 00:44:11.398037','info','security_review','Security Review → READY','null');
INSERT INTO "workflow_events" VALUES(42,1,'2026-12-23 00:44:11.398038','info','consolidate','Consolidate Findings → PENDING','null');
INSERT INTO "workflow_events" VALUES(43,1,'2026-12-23 00:44:12.895892','info','code_review','Starting Code Review in a fresh conversation for review round 2','null');
INSERT INTO "workflow_events" VALUES(44,1,'2026-12-23 00:44:12.896636','info','code_review','Code Review → RUNNING: Launching agent','null');
INSERT INTO "workflow_events" VALUES(45,1,'2026-12-23 00:44:13.420000','info','code_review','Code Review started: stub in zellij tab ''Code Review'' (cwd C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\worktrees\FLOW-F34837\src)','{"harness": "stub", "requestedModel": null}');
INSERT INTO "workflow_events" VALUES(46,1,'2026-12-23 00:44:13.420003','info','code_review','Code Review → RUNNING: Run #2 (stub)','null');
INSERT INTO "workflow_events" VALUES(47,1,'2026-12-23 00:44:14.958525','info','security_review','Starting Security in a fresh conversation for review round 2','null');
INSERT INTO "workflow_events" VALUES(48,1,'2026-12-23 00:44:14.959186','info','security_review','Security Review → RUNNING: Launching agent','null');
INSERT INTO "workflow_events" VALUES(49,1,'2026-12-23 00:44:15.526532','info','security_review','Security Review started: stub in zellij tab ''Security'' (cwd C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\worktrees\FLOW-F34837\src)','{"harness": "stub", "requestedModel": null}');
INSERT INTO "workflow_events" VALUES(50,1,'2026-12-23 00:44:15.526534','info','security_review','Security Review → RUNNING: Run #2 (stub)','null');
INSERT INTO "workflow_events" VALUES(51,1,'2026-12-23 00:44:15.562059','info','code_review','Code Review → COMPLETED: 0 finding(s), 0 blocking — approved','null');
INSERT INTO "workflow_events" VALUES(52,1,'2026-12-23 00:44:17.466727','info','security_review','Security Review → COMPLETED: 0 finding(s), 0 blocking — approved','null');
INSERT INTO "workflow_events" VALUES(53,1,'2026-12-23 00:44:17.466729','info','consolidate','Consolidate Findings → READY','null');
INSERT INTO "workflow_events" VALUES(54,1,'2026-12-23 00:44:17.466729','info','consolidate','Consolidate Findings → RUNNING','null');
INSERT INTO "workflow_events" VALUES(55,1,'2026-12-23 00:44:17.470311','info','consolidate','Consolidate Findings → COMPLETED: Iteration 2: no blocking findings — reviews passed','null');
INSERT INTO "workflow_events" VALUES(56,1,'2026-12-23 00:44:17.470313','info',NULL,'Code Review passed and Security Review passed','null');
INSERT INTO "workflow_events" VALUES(57,1,'2026-12-23 00:44:17.470314','info','final_architect','Final Architect Verification → READY','null');
INSERT INTO "workflow_events" VALUES(58,1,'2026-12-23 00:44:18.988812','info','final_architect','Final Architect Verification → RUNNING: Launching agent','null');
INSERT INTO "workflow_events" VALUES(59,1,'2026-12-23 00:44:19.514864','info','final_architect','Final Architect Verification started: stub in zellij tab ''Architect'' (cwd C:\Users\dev\AppData\Local\Temp\agentflow-contract-python-wa1d_ffi\worktrees\FLOW-F34837\src)','{"harness": "stub", "requestedModel": null}');
INSERT INTO "workflow_events" VALUES(60,1,'2026-12-23 00:44:19.514866','info','final_architect','Final Architect Verification → RUNNING: Run #1 (stub)','null');
INSERT INTO "workflow_events" VALUES(61,1,'2026-12-23 00:44:19.933801','info','final_architect','Final Architect Verification → COMPLETED: Assessment received. Risk LOW','null');
INSERT INTO "workflow_events" VALUES(62,1,'2026-12-23 00:44:19.933802','info',NULL,'Final assessment received. Risk: LOW','null');
INSERT INTO "workflow_events" VALUES(63,1,'2026-12-23 00:44:19.936727','info','ready_for_pr','Ready for PR → WAITING_FOR_APPROVAL: Confirm the assessment to mark Ready for PR','null');
INSERT INTO "workflow_events" VALUES(64,1,'2026-12-23 00:44:20.218834','info','ready_for_pr','Ready for PR → COMPLETED: Ready for PR','null');
INSERT INTO "workflow_events" VALUES(65,1,'2026-12-23 00:44:20.218836','info',NULL,'Task is READY_FOR_PR','null');
CREATE TABLE workflow_nodes (
	id INTEGER NOT NULL, 
	task_id INTEGER NOT NULL, 
	"key" VARCHAR(64) NOT NULL, 
	kind VARCHAR(32) NOT NULL, 
	label VARCHAR(128) NOT NULL, 
	role VARCHAR(64), 
	state VARCHAR(32) NOT NULL, 
	execution_mode VARCHAR(32) NOT NULL, 
	iteration INTEGER NOT NULL, 
	checkpoint_sha VARCHAR(64), 
	message TEXT, 
	error TEXT, 
	config_override JSON NOT NULL, 
	updated_at DATETIME NOT NULL, 
	PRIMARY KEY (id), 
	FOREIGN KEY(task_id) REFERENCES tasks (id)
);
INSERT INTO "workflow_nodes" VALUES(1,1,'architect','agent','Architect','architect','COMPLETED','manual',0,NULL,'Stub discovery complete',NULL,'{}','2026-12-23 00:44:04.167315');
INSERT INTO "workflow_nodes" VALUES(2,1,'requirements_gate','approval','Requirements Approval',NULL,'COMPLETED','approval_required',0,NULL,'Requirements approved',NULL,'{}','2026-12-23 00:44:04.307578');
INSERT INTO "workflow_nodes" VALUES(3,1,'implementer','agent','Implementer','implementer','COMPLETED','automatic',2,'f5a634c9091831d2ef8da33045d35460dc3265ee','Stub implementation: appended to STUB_NOTES.md',NULL,'{}','2026-12-23 00:44:11.398312');
INSERT INTO "workflow_nodes" VALUES(4,1,'code_review','agent','Code Review','code_reviewer','COMPLETED','automatic',2,'f5a634c9091831d2ef8da33045d35460dc3265ee','0 finding(s), 0 blocking — approved',NULL,'{}','2026-12-23 00:44:15.562174');
INSERT INTO "workflow_nodes" VALUES(5,1,'security_review','agent','Security Review','security_reviewer','COMPLETED','automatic',2,'f5a634c9091831d2ef8da33045d35460dc3265ee','0 finding(s), 0 blocking — approved',NULL,'{}','2026-12-23 00:44:17.466982');
INSERT INTO "workflow_nodes" VALUES(6,1,'consolidate','system','Consolidate Findings',NULL,'COMPLETED','automatic',2,NULL,'Iteration 2: no blocking findings — reviews passed',NULL,'{}','2026-12-23 00:44:17.470812');
INSERT INTO "workflow_nodes" VALUES(7,1,'final_architect','agent','Final Architect Verification','architect','COMPLETED','automatic',2,'f5a634c9091831d2ef8da33045d35460dc3265ee','Assessment received. Risk LOW',NULL,'{}','2026-12-23 00:44:19.933984');
INSERT INTO "workflow_nodes" VALUES(8,1,'ready_for_pr','terminal','Ready for PR',NULL,'COMPLETED','approval_required',0,NULL,'Ready for PR',NULL,'{}','2026-12-23 00:44:20.219024');
CREATE INDEX ix_deleted_run_spend_charged_at ON deleted_run_spend (charged_at);
CREATE UNIQUE INDEX ix_projects_slug ON projects (slug);
CREATE UNIQUE INDEX ix_tasks_jira_key ON tasks (jira_key);
CREATE INDEX ix_tasks_project_id ON tasks (project_id);
CREATE INDEX ix_autopilot_tasks_ticket_key ON autopilot_tasks (ticket_key);
CREATE INDEX ix_workflow_nodes_task_id ON workflow_nodes (task_id);
CREATE INDEX ix_agent_sessions_task_id ON agent_sessions (task_id);
CREATE INDEX ix_review_findings_task_id ON review_findings (task_id);
CREATE INDEX ix_workflow_events_task_id ON workflow_events (task_id);
CREATE INDEX ix_task_artifacts_task_id ON task_artifacts (task_id);
CREATE INDEX ix_agent_questions_task_id ON agent_questions (task_id);
CREATE UNIQUE INDEX ix_agent_questions_uid ON agent_questions (uid);
CREATE INDEX ix_chat_threads_task_id ON chat_threads (task_id);
CREATE INDEX ix_node_runs_task_id ON node_runs (task_id);
CREATE INDEX ix_node_runs_node_id ON node_runs (node_id);
CREATE INDEX ix_implementation_work_items_task_id ON implementation_work_items (task_id);
CREATE INDEX ix_agent_access_task_id ON agent_access (task_id);
COMMIT;
