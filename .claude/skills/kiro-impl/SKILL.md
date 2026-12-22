---
name: kiro-impl
description: Implement approved tasks using TDD with native subagent dispatch. Runs all pending tasks autonomously or selected tasks manually.
disable-model-invocation: true
allowed-tools: Read, Write, Edit, MultiEdit, Bash, Glob, Grep, Agent, WebSearch, WebFetch
argument-hint: <feature-name> [task-numbers] [--review required|inline|off]
---

# kiro-impl Skill

## Role
You operate in two modes:
- **Autonomous mode** (no task numbers): Dispatch a fresh subagent per task, with independent review after each
- **Manual mode** (task numbers provided): Execute selected tasks directly in the main context

## Core Mission
- **Success Criteria**:
  - All tests written before implementation code
  - Code passes all tests with no regressions
  - Tasks marked as completed in tasks.md
  - Implementation aligns with design and requirements
  - Task completion follows the selected review mode

## Review Mode
- Default review mode is `required`
- Accept explicit forms: `--review required|inline|off`
- Also accept clear natural-language opt-outs such as `skip review` or `without review` as `off`
- If the request is ambiguous, keep `required`

## Execution Steps

### Step 0: Bring in the remote default branch (always first, both modes)

Run this before reading any spec file, on every invocation, including a resumed run or a run with task numbers. Never skip it because the branch looks recent.

1. `{remote}`: `origin` if `git remote` lists it, else the only remote. With no remote, or several without `origin`, warn once and go to Step 1.
2. `{default-branch}`: `git symbolic-ref --quiet --short refs/remotes/{remote}/HEAD` without the `{remote}/` prefix; if empty, the local `main`, else the local `master`. If none resolves, STOP and report.
3. `git fetch {remote} {default-branch}`. If it fails, STOP and report; do not implement on a possibly stale base.
4. `git merge --no-edit {remote}/{default-branch}` (on the default branch itself: `git merge --ff-only {remote}/{default-branch}`). Resolve conflicts and complete the merge; never force, reset, stash, or discard local changes. If the merge cannot start (e.g. uncommitted changes in the way) or a conflict cannot be resolved with confidence, run `git merge --abort` when a merge is in progress, then STOP and report the cause and the files involved.
5. `git merge-base --is-ancestor {remote}/{default-branch} HEAD` must exit 0; otherwise STOP and report.
6. Report one line: how many commits came in (or `Already up to date`), with the short SHA of `{remote}/{default-branch}`. If commits came in, re-read in Step 1 any spec or steering file they changed, even if it is already in the conversation.

### Step 1: Gather Context

Reuse steering/spec context already available from conversation; load missing context below.
Select skills for the current task even when steering/spec context is already available:
- `.kiro/specs/{feature}/spec.json` and `tasks.md` for approvals, task selection, and dependencies
- Referenced sections of `requirements.md` and `design.md`, expanding to related contracts as needed for the selected task
- Core steering context: `product.md`, `tech.md`, `structure.md`
- Additional steering files only when directly relevant to the selected task's boundary, runtime prerequisites, integrations, domain rules, security/performance constraints, or team conventions that affect implementation or validation
- Use explicitly requested skills and task-relevant local skills/playbooks, including design, accessibility, and UX. Select by description and read only needed guidance, even for small tasks; preserve required checks and host/project rules.

#### Preflight

**Determine dispatch model and effort** (added 2026-11-14 by developer request — same text as areka 967d0889: the tier comes from tasks.md and applies whatever model this session runs on; Opus has handled almost all implementation, so Fable is kept for the narrow judgment tier and late escalation, and sonnet takes the first attempt whenever the design gives the exact shape):
- Each executable task carries `_Dispatch: <tier>[, effort <level>] — <reason>_`, written by `/kiro-spec-tasks` with the criteria in `../kiro-spec-tasks/rules/tasks-generation.md` section "5.5 Dispatch Tier" (resolved relative to this skill's directory). Use that tier. A task without the line (tasks.md written before 2026-11-14) gets its tier from the same criteria, with the reason `(no annotation)`.
- Every dispatch sets the Agent tool's `model` and `effort` from one ladder, independent of this session's own model (an Opus session still dispatches `"fable"`, a Fable session still dispatches `"sonnet"`):

  | Step | `model` | `effort` |
  |---|---|---|
  | 1 | `"sonnet"` | `"medium"` |
  | 2 | `"opus"` | omit (session default) |
  | 3 | `"opus"` | `"high"` |
  | 4 | `"fable"` | `"medium"` |
  | 5 | `"fable"` | `"high"` |
  | 6 | `"fable"` | `"xhigh"` |

- First implementer dispatch: mechanical → step 1, standard → step 2, judgment → step 4. An `effort <level>` in the annotation replaces that step's effort for the first dispatch only.
- Every later implementer dispatch of the same task (after `REJECTED`, or the new implementer after `RETRY_TASK`) and every debugger dispatch (Step 3g) goes one step above the task's previous implementer or debugger dispatch, capped at step 6. `NEEDS_CONTEXT` and status/verdict format re-dispatches repeat the step of the dispatch they repeat.
- Reviewer (Step 3c, and a fresh reviewer in manual mode): `"opus"` with `effort` omitted; `"fable"` with `effort: "medium"` when the task is judgment-tier or its latest implementer ran on Fable.
- Record every decision in the run output, one line per dispatch: `dispatch model: <task id> <role> → <model>/<effort> (step <n>, <tier>: <reason>)`.

**Validate approvals**:
- Verify tasks are approved in spec.json (stop if not, see Safety & Fallback)

**Discover validation commands**:
- Inspect repository-local sources of truth in this order: project scripts/manifests (`package.json`, `pyproject.toml`, `go.mod`, `Cargo.toml`, app manifests), task runners (`Makefile`, `justfile`), CI/workflow files, existing e2e/integration configs, then `README*`
- Derive a canonical validation set for this repo: `TEST_COMMANDS`, `BUILD_COMMANDS`, and `SMOKE_COMMANDS`
- Prefer commands already used by repo automation over ad hoc shell pipelines
- Keep the full suite out of `TEST_COMMANDS`: it runs once per spec, in `/kiro-complete`. Give implementers and reviewers the tests of the crates the task touches. When a task or the design asks for a full-suite run, run the tests of the touched crates instead and add `full suite: left to /kiro-complete` to `## Implementation Notes`; that satisfies the condition. Exception: a task that changes the full-suite script itself runs it.
- On a local Windows PC, write every test command in the form of steering `tech.md` 「テストの一時フォルダ」 (`TEMP` and `TMP` point to the worktree's `target/test-tmp`), and tell every implementer, reviewer and debugger to use that form for each test run, their own extra runs included. Not needed in a cloud session (Linux)
- For `SMOKE_COMMANDS`, choose the lightest trustworthy runtime-liveness check for the app shape (for example: root URL load, Electron launch, CLI `--help`, service health endpoint, mobile simulator/e2e harness if one already exists)
- Keep the full command set in the parent context, and pass only the task-relevant subset to implementer and reviewer subagents

**Establish repo baseline**:
- Run `git status --porcelain` and note any pre-existing uncommitted changes

**Cloud session** (`CLAUDE_CODE_REMOTE=true`): read `.kiro/steering/cloud.md` now. There is no desk in the cloud: skip every Desk step in this skill silently (see the note at the top of "Desk coordination"). When the implementation is done and a real-machine check (SSP, areka) is left, hand it to a local PC session as its "実機の確認" section says.

**Desk preflight and watch** (last Preflight step, both modes): Desk timing 1 in "Desk coordination (areka-impl-watch)" below.

### Step 2: Select Tasks & Determine Mode

**Parse arguments**:
- Extract feature name from first argument
- If task numbers provided (e.g., "1.1" or "1,2,3"): **manual mode**
- If no task numbers: **autonomous mode** (all pending tasks)
- Determine review mode from the invocation:
  - `--review required` or omitted → `required`
  - `--review inline` → `inline`
  - `--review off`, `skip review`, or `without review` → `off`

**Build task queue**:
- Read tasks.md, identify actionable sub-tasks (X.Y numbering like 1.1, 2.3)
- Major tasks (1., 2.) are grouping headers, not execution units
- Skip tasks with `_Blocked:_` annotation
- For each selected task, check `_Depends:_` annotations -- verify referenced tasks are `[x]`
- If prerequisites incomplete, execute them first or warn the user
- Use `_Boundary:_` annotations to understand the task's component scope

### Step 3: Execute Implementation

#### Autonomous Mode (subagent dispatch)

**Iteration discipline**: Process exactly ONE sub-task (e.g., 1.1) per iteration. Do NOT batch multiple sub-tasks into a single subagent dispatch. Each iteration follows the full cycle: dispatch implementer → review → commit → re-read tasks.md → next.

**Context management**: Re-read `tasks.md` before each iteration. Carry forward the task outcome, commit/evidence references, unresolved constraints, and relevant Implementation Notes; do not repeat completed worker transcripts in later handoffs.

**Delegation scope**: Use native subagents for these task-local steps, passing the focused inputs below rather than the full parent conversation. Independent feature/PR chats and their worktrees are managed through the host; do not create a standalone chat for each implementation or review step.

For each task (one at a time):

**Desk** (see "Desk coordination (areka-impl-watch)"): before each task apply Desk timing 2 (stop request, handing the task over without a desk), whose waiting rule also applies whenever a desk request waits for its turn; on a `MISSING: ... desk` answer, a granted turn or a `DESK_RUN_DONE` answer Desk timing 3; on a stop request Desk timing 4, then Desk timing 5 on resume; Desk timings 8 and 9 whenever they occur.

**a) Dispatch implementer**:
- Read `templates/implementer-prompt.md` from this skill's directory
- Construct a prompt by combining the template with task-specific context:
  - Task description and boundary scope
  - Paths to spec files: requirements.md, design.md, tasks.md
  - Exact requirement and design section numbers this task must satisfy (using source numbering, NOT invented `REQ-*` aliases)
  - Task-relevant steering context and parent-discovered validation commands (tests/build/smoke as relevant)
  - Selected skill/playbook paths and concise task-relevant guidance, including required checks; inline necessary guidance when the worker cannot access those paths
  - Whether the task is behavioral (Feature Flag Protocol) or non-behavioral
  - **Previous learnings**: Include any `## Implementation Notes` entries from tasks.md that are relevant to this task's boundary or dependencies (e.g., "better-sqlite3 requires separate rebuild for Electron"). This prevents the same mistakes from recurring.
- The implementer subagent will read the spec files and build its own Task Brief (acceptance criteria, completion definition, design constraints, verification method) before implementation
- Preserve this task context, including selected skill guidance, on every implementer re-dispatch (context requests, review remediation, and debug retries); append the new context or feedback.
- Append the two desk sentences of "Desk coordination (areka-impl-watch)" verbatim to the end of every implementer prompt (only the first while desk steps are off)
- Dispatch via **Agent tool** as a fresh subagent; set `model` and `effort` from the Preflight ladder for this task

**Effort escalation** (local customization — keep when regenerating this skill): this skill explicitly sets the Agent tool's `model` and `effort` on every implementer, reviewer and debugger dispatch from the Preflight ladder and reviewer rule; an explicit level may sit below the session default, and that is intended.

**b) Handle implementer status**:
- Parse implementer status only from the exact `## Status Report` block and `- STATUS:` field.
- If `STATUS` is missing, ambiguous, or replaced with prose, re-dispatch the implementer once requesting the exact structured status block only. Do NOT proceed to review without a parseable `READY_FOR_REVIEW | BLOCKED | NEEDS_CONTEXT` value.
- **READY_FOR_REVIEW** → proceed to review
- **BLOCKED** → dispatch debug subagent (see section below); do NOT immediately skip
- **NEEDS_CONTEXT** with `MISSING: exclusive-test desk` or `MISSING: load-test desks` → request the desk and continue the same subagent per Desk timing 3 (not counted as the one re-dispatch below, no effort escalation)
- **NEEDS_CONTEXT** with `DESK_RUN_DONE` → return the desk at once and, if red, continue fixing without it per Desk timing 3 (not counted as the one re-dispatch below, no effort escalation)
- **NEEDS_CONTEXT** → re-dispatch once with the requested additional context; if still unresolved → dispatch debug subagent

**c) Review the task**:
- If review mode is `required`:
  - Read `templates/reviewer-prompt.md` from this skill's directory
  - Resolve `../kiro-review/SKILL.md` relative to this skill's directory and pass its absolute path as `REVIEW_PROTOCOL_PATH`
  - Construct a review prompt with:
    - The task description and relevant spec section numbers
    - Paths to spec files (requirements.md, design.md) so the reviewer can read them directly
    - The implementer's status report (for reference only — reviewer must verify independently)
  - The reviewer must apply the `kiro-review` protocol to this task-local review.
  - Preserve the existing task-specific context: task text, spec refs, `_Boundary:_` scope, validation commands, implementer report, and the actual `git diff` as the primary source of truth.
  - Validation commands for the reviewer leave out UI-test and load-test steps unless the main conversation holds the desk for them at this handoff, and the reviewer prompt then carries the no-desk sentence ("Test commands for the reviewer" in "Desk coordination (areka-impl-watch)")
  - The reviewer subagent will run `git diff` itself to read the actual code changes and verify against the spec
  - Dispatch via **Agent tool** as a fresh subagent; set `model` by the Preflight reviewer rule for this task
- If review mode is `inline`:
  - Apply `kiro-review` in the parent context using the same task evidence and the actual `git diff`
- If review mode is `off`:
  - Skip task-local review
  - Record in the parent context that task-local review was skipped for this task

**d) Handle reviewer verdict**:
- If review mode is `off`:
  - Do not fabricate a reviewer verdict
  - Before marking the task `[x]` or making any success claim, apply `kiro-verify-completion` using fresh evidence from the current code state; then mark task `[x]` in tasks.md and perform selective git commit
- Otherwise:
  - Parse reviewer verdict only from the exact `## Review Verdict` block and `- VERDICT:` field.
  - If `VERDICT` is missing, ambiguous, or replaced with prose, re-dispatch the reviewer once requesting the exact structured verdict only. Do NOT mark the task complete, commit, or continue to the next task without a parseable `APPROVED | REJECTED` value.
  - **APPROVED** → before marking the task `[x]` or making any success claim, apply `kiro-verify-completion` using fresh evidence from the current code state; then mark task `[x]` in tasks.md and perform selective git commit
  - **REJECTED (round 1-2)** → re-dispatch implementer with review feedback (one ladder step up, see Preflight)
  - **REJECTED (round 3)** → dispatch debug subagent (see section below)

**e) Commit** (parent-only, selective staging):
- Stage only the files actually changed for this task, plus tasks.md
- **NEVER** use `git add -A` or `git add .`
- Use `git add <file1> <file2> ...` with explicit file paths
- Commit message format: `feat(<feature-name>): <task description>`

**f) Record learnings**:
- If this task revealed cross-cutting insights, append a one-line note to the `## Implementation Notes` section at the bottom of tasks.md

**g) Debug subagent** (triggered by BLOCKED, NEEDS_CONTEXT unresolved, or REJECTED after 2 remediation rounds):

- Read `templates/debugger-prompt.md` from this skill's directory
- Resolve `../kiro-debug/SKILL.md` relative to this skill's directory and pass its absolute path as `DEBUG_PROTOCOL_PATH`
- Supply the task brief/boundary, exact spec references, failure output, reviewer findings, current changed files/diff, and relevant Implementation Notes/runtime constraints
- Include attempted fixes and their observed results concisely, without copying the failed workers' conversation history
- Append the two desk sentences of "Desk coordination (areka-impl-watch)" verbatim to the end of the prompt (only the first while desk steps are off)
- Dispatch via **Agent tool** as a fresh subagent with `model` and `effort` one ladder step up (see Preflight); it reads the canonical `kiro-debug` procedure itself

**Handle debug report**:
- Require a `## Debug Report` and parse its exact `- NEXT_ACTION:` field (`RETRY_TASK | BLOCK_TASK | STOP_FOR_HUMAN`). If the protocol or a valid report is missing, stop this feature (Desk timing 7) and report the missing input; do not guess a next action or dispatch another implementer.
- If `NEXT_ACTION: STOP_FOR_HUMAN` → append `_Blocked: <ROOT_CAUSE>_` to tasks.md, stop the feature run (Desk timing 7), and report that human review is required before continuing
- If `NEXT_ACTION: BLOCK_TASK` → append `_Blocked: <ROOT_CAUSE>_` to tasks.md, skip to next task
- If `NEXT_ACTION: RETRY_TASK` → preserve the current worktree; do NOT reset or discard unrelated changes. Spawn a **new** implementer subagent (one ladder step up, see Preflight) with the original task context (including selected skill guidance), the debug report's `FIX_PLAN`, `NOTES`, and the current `git diff`, and require it to repair the task with explicit edits only
  - If the new implementer succeeds (READY_FOR_REVIEW → reviewer APPROVED) → normal flow
  - If the new implementer also fails → repeat debug cycle (max 2 debug rounds total). After 2 failed debug rounds → append `_Blocked: debug attempted twice, still failing — <ROOT_CAUSE>_` to tasks.md, skip
- **Max 2 debug rounds per task**. Each round: fresh debug subagent → fresh implementer. If still failing after 2 rounds, the task is blocked.
- Record debug findings in `## Implementation Notes` (this helps subsequent tasks avoid the same issue)

**`(P)` markers**: Tasks marked `(P)` in tasks.md indicate they have no inter-dependencies and could theoretically run in parallel. However, kiro-impl processes them sequentially (one at a time) to avoid git conflicts and simplify review. The `(P)` marker is informational for task planning, not an execution directive.

**Completion check**: If all remaining tasks are BLOCKED, run Desk timing 7 (`leave`), then stop and report blocked tasks with reasons to the user.

#### Manual Mode (main context)

For each selected task (the same Desk timing 2, 3, 4, 5, 8 and 9 as in Autonomous mode apply; with no implementer, the main conversation starts every task without requesting a desk, requests the exclusive-test desk right before a UI-test step and the load-test desks right before a measurement whose preparation is done, runs the step once after the turn, and runs `return` as soon as that run ends, per the Manual-mode bullet of timing 3):

**1. Build Task Brief**:
Before writing any code, read the relevant sections of requirements.md and design.md for this task and clarify:
- What observable behaviors must be true when done (acceptance criteria)
- What files/functions/tests must exist (completion definition)
- What technical decisions to follow from design.md (design constraints)
- How to confirm the task works (verification method)

**2. Execute TDD cycle** (Kent Beck's RED → GREEN → REFACTOR):
- **RED**: Write test for the next small piece of functionality based on the acceptance criteria. Test should fail.
- **GREEN**: Implement simplest solution to make test pass, following the design constraints.
- **REFACTOR**: Improve code structure, remove duplication. All tests must still pass.
- **VERIFY**: All tests pass (new and existing), no regressions. Confirm verification method passes.
- **REVIEW**:
  - `required`: Apply `kiro-review` before marking the task complete. If the host supports fresh subagents in manual mode, use a fresh reviewer (`model` by the Preflight reviewer rule, with this session's model as the implementer's); otherwise perform the review in the main context using the `kiro-review` protocol. Do NOT continue until the verdict is parseably `APPROVED`.
  - `inline`: Apply `kiro-review` in the main context before marking the task complete.
  - `off`: Skip task-local review, but note that `kiro-validate-impl` becomes the primary quality gate before any feature-level completion claim.
- **MARK COMPLETE**:
  - `required|inline`: Only after review returns `APPROVED`, apply `kiro-verify-completion`, then update the checkbox from `- [ ]` to `- [x]` in tasks.md.
  - `off`: Apply `kiro-verify-completion`, then update the checkbox from `- [ ]` to `- [x]` in tasks.md.

### Step 4: Final Validation

**Desk**: before this step apply Desk timing 6 (not stopped, holding no desk). When the run ends in any way (GO, NO-GO stop, MANUAL_VERIFY_REQUIRED stop, STOP_FOR_HUMAN, missing debug report stop, BLOCKED, developer abandon, or all tasks BLOCKED) apply Desk timing 7 (`leave`), in both modes.

**Autonomous mode**:
- After all tasks complete, run `/kiro-validate-impl {feature}` as a GO/NO-GO gate. It runs the tests of the touched crates, not the full suite
- If validation returns GO → before reporting feature success, apply `kiro-verify-completion` to the feature-level claim using the validation result and fresh supporting evidence
- If validation returns NO-GO:
  - Fix only concrete findings from the validation report
  - Cap remediation at 3 rounds; if still NO-GO, stop (Desk timing 7) and report remaining findings
- If validation returns MANUAL_VERIFY_REQUIRED → stop (Desk timing 7) and report the missing verification step

**Manual mode**:
- Suggest running `/kiro-validate-impl {feature}` but do not auto-execute
- If review mode is `off`, treat `/kiro-validate-impl {feature}` as mandatory before any feature-level success claim

## Feature Flag Protocol

For tasks that add or change behavior, enforce RED → GREEN with a feature flag:

1. **Add flag** (OFF by default): Introduce a toggle appropriate to the codebase (env var, config constant, boolean, conditional -- agent chooses the mechanism)
2. **RED -- flag OFF**: Write tests for the new behavior. Run tests → must FAIL. If tests pass with flag OFF, the tests are not testing the right thing. Rewrite.
3. **GREEN -- flag ON + implement**: Enable the flag, write implementation. Run tests → must PASS.
4. **Remove flag**: Make the code unconditional. Run tests → must still PASS.

**Skip this protocol for**: refactoring, configuration, documentation, or tasks with no behavioral change.

## Desk coordination (areka-impl-watch)

> **In a cloud session (`CLAUDE_CODE_REMOTE=true`) skip this whole section**, preflight included. The desks only arbitrate between sessions on one local PC. Append neither of the two desk sentences to any prompt, tell the developer nothing about it, and leave it out of the final report.

Parallel sessions share the desks of the console app `areka-impl-watch.exe`: the **implementation desk** (one per machine; every working participant is on it, and a load test can hold it alone as the **sole desk**, which stops everyone else), the **exclusive-test desk** (one per machine; one holder at a time; in pasta taken only for UI tests; it never stops anyone) and the **merge desk** (one per repository; `kiro-complete` takes it, this skill never does). The app's state is the source of truth; this section is the convention for calling it. The app and its runbook live in the areka repository (runbook: `C:\home\maz\git\areka\doc\impl-watch.md`); pasta only calls the installed exe.

- **Only the main conversation calls desk commands.** Implementer, reviewer, debugger and validator subagents never run `areka-impl-watch.exe` (one session = one participant).
- **One session per worktree uses the desk.** Two sessions in the same worktree get the same id and remove each other's watch.
- The desk is a helper. When it cannot be used, skip the desk steps for this run only and keep working; never let the desk stop implementation.
- Hold the exclusive-test desk only while a step that needs it runs, never while implementing or fixing. Other sessions keep implementing while you wait for it or hold it.

### Desk criteria (pasta's version of section 1 "判定の基準" of `C:\home\maz\git\areka\doc\impl-watch.md`)

pasta narrows the first row to UI tests: pasta's own full test (`cargo test --all`) and builds take no exclusive-test desk (developer decision 2026-10-19, kept on 2026-12-22).

| Step | Desk to take |
|---|---|
| First row. **UI tests**: a check that stands up areka, a ghost or a window on the real desktop (SSP real-machine checks and `--ignored` tests that show a window included), a check that operates the desktop with `SendInput` or computer-use | exclusive-test desk (`--desk test`) |
| Second row. **Load tests**: quiet-CPU measurement, deliberate CPU-load reproduction, timing comparison, with or without a window | exclusive-test desk and sole desk (`--desk test,sole`) |
| Neither: tests that show no window and measure no load (drawing into memory and comparing pixels, CLI, network; the same with `--ignored` and on the real GPU), runs that only observe memory size (even with a window), `cargo test --all`, `cargo test -p <crate>`, a full test that `/kiro-validate-impl` runs by exception, clippy, format checks, builds | none (they run on the implementation desk) |

`--ignored` does not decide the desk; whether the test shows a window or measures load does.

Decide from the task text, its `_Boundary:_` and the design's verification description whether a task contains a step of the first or the second row.

### Desk preflight (one foreground Bash, once at the start of the run)

```bash
ID=$(basename "$(git rev-parse --show-toplevel)"); R=$(basename "$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")")
if [ -z "$AREKA_IMPL_WATCH_HOME" ]; then echo "desk: skip no-home"
elif [ ! -f "$AREKA_IMPL_WATCH_HOME/areka-impl-watch.exe" ]; then echo "desk: skip no-exe"
elif ! [[ "$ID" =~ ^[A-Za-z0-9._-]{1,100}$ && "$R" =~ ^[A-Za-z0-9._-]{1,100}$ ]]; then echo "desk: skip bad-name $ID $R"
else echo "desk: id=$ID repo=$R"; fi
```

- `<ID>` (`--id`) is the name of the worktree's top folder, so a new Claude session in the same worktree gets the same id.
- `<R>` (`--repo`) is the name of the folder that holds the common git folder (`.git`); it is the same from every worktree of the repository. Do not use the `origin` URL (it may carry credentials).
- `--name` (and `merge --spec`) is the spec name `<feature>`.
- `desk: skip no-home|no-exe|bad-name`: do not make up other values. Remember the reason, tell the developer one Japanese line, keep it in the final report, and call no desk command for the rest of the run:
  - `no-home`: `机の段を飛ばしました（環境変数 AREKA_IMPL_WATCH_HOME が空）`
  - `no-exe`: `机の段を飛ばしました（置き場所に areka-impl-watch.exe が無い）。置くには: <install command below>`
  - `bad-name`: `机の段を飛ばしました（作業木かリポジトリの名前が識別の形に合わない: <ID> <R>）`
- `desk: id=<ID> repo=<R>`: remember both values and write them literally into every later command (Bash variables do not survive between commands). If they are lost to context compaction, run the preflight again (it prints the same values).

### Call form (every desk command)

```bash
"$AREKA_IMPL_WATCH_HOME/areka-impl-watch.exe" <command> <args> 2>&1; echo "exit=$?"
```

- `2>&1` puts the one stderr line (`gone:`, `not applied:`, `already running`, refusals) into the same output. Read only the last `exit=<n>` and the one or two lines before it.
- **Background** (Bash `run_in_background`): `watch`, `merge --wait`, `request --wait`, `stopped --wait`, `resume`. When starting one, remember its kind and its run id ("own waits").
- **Foreground**: `leave`, `merged`, `return`, `cancel`, `loadrunning`, and `status` only when investigating a reason.
- The desk requests and the return this skill makes:
  ```bash
  "$AREKA_IMPL_WATCH_HOME/areka-impl-watch.exe" request --id <ID> --repo <R> --desk test --purpose "<what>" --wait 2>&1; echo "exit=$?"
  "$AREKA_IMPL_WATCH_HOME/areka-impl-watch.exe" request --id <ID> --repo <R> --desk test,sole --purpose "<what, roughly how many minutes>" --wait 2>&1; echo "exit=$?"
  "$AREKA_IMPL_WATCH_HOME/areka-impl-watch.exe" return --id <ID> 2>&1; echo "exit=$?"
  ```
  The turn comes as `granted test` or `granted test,sole; stopped: <ids>` (`stopped: none` when nobody had to stop). `return` without `--desk` returns every desk you hold but the merge desk (this skill never holds one) and prints `returned <desks>`.

### How each ending is handled

| Ended | Output | Do |
|---|---|---|
| watch | `exit=0`, `stop requested by <X>` | Stop request. Follow Desk timing 4 |
| watch | `exit=0`, `already stopped; ...` | Do not record "stopped" again; run `resume` in the background |
| watch | `exit=1`, `AREKA_IMPL_WATCH_HOME ...` | Stop the desk steps for this run; one line with the stderr line as is; keep it in the final report |
| watch | `exit=1`, `a watch wait for <ID> is already running` | If your own watch is running, do nothing. If you have no record of one, run the leftover-watch removal one-liner below in the background and tell one line. If you held a request, request again before that one-liner ends |
| watch | `exit=1`, anything else | Start the watch again once, at once. If the restart ends with the same `exit=1` line, follow the exit-1 rows below; if still broken, stop the desk steps for this run and keep it in the final report |
| watch | `exit=3` | If it is not the current watch (the last watch run started), do nothing. If it is the current watch and participation has ended (run-end `leave`), do nothing. Otherwise tell one line, start the watch again and re-submit any request you held (if you held a desk, Desk timing 8) |
| resume wait (`stopped --wait`, `resume`) | `exit=0`, `resumed` | Start the watch again, then continue from the step after where you stopped (Desk timing 5) |
| resume wait | `exit=0`, `stop requested again by <X>` | Do not go back to work; run `stopped --wait` again |
| resume wait | `exit=3` | Start the watch again and continue |
| resume wait | `exit=1`, `a resume wait for <ID> is already running` | The earlier resume wait is still running. Do nothing |
| `request --wait` | `exit=0`, `granted test` / `granted test,sole; stopped: ...` | The turn came (Desk timing 3) |
| `request --wait` | `exit=3`, `not applied: desks are held; only a merge holder may add the test desk` | You requested while holding a desk. The state did not change. Do not read `status`: `return` the desks you hold, then request again; tell one line |
| `request --wait` | `exit=3`, `not applied: a different desk request is already waiting` | A request for another desk set is waiting under this id. The state did not change. Do not read `status`. Do not call `return` either: while your load-test request holds the exclusive-test desk and waits for the others to stop, `return` withdraws that request; at any other time it removes no request. If you remember starting that request yourself (e.g. a load-test request of Desk timing 3), do not request again (it is refused again): wait for its turn, finish that turn per Desk timing 3 including its `return`, then request again; tell one line. If you have no record of one, it is a leftover of an earlier session in this worktree (same id) and its turn would hold the desk with nobody to return it: `cancel --id <ID>` in the foreground, request again at once, one line (`cancel` also drops any merge desk or merge request under this id; this skill holds none, and only one session per worktree uses the desk) |
| `request --wait` | `exit=3`, `not applied: a merge request is waiting; ...` | This skill never requests the merge desk, so another session in this worktree or a leftover record is waiting for it under this id. The state did not change. Do not `cancel` it (that would drop the other session's merge request); tell one line and wait for the developer's instruction |
| `request --wait` | `exit=3`, `gone: request gone` | The request was dropped (cancel, run end, reclaimed, cleared). If you ran `cancel` yourself, or `return` while your load-test request was waiting for the others to stop, do nothing. Otherwise tell one line, start the watch again first, then request again (if you held a desk, Desk timing 8) |
| `request --wait` | `exit=1`, `a request wait for <ID> is already running` | If your own wait is running, do nothing. If you have no record of one: `cancel --id <ID>`, request again, one line |
| `request --wait`, resume wait | `exit=1`, anything else (except `state.lock is busy ...`) | The wait ended by itself, so while stop-requested, stopped, or resumed without a restarted watch you may have been dropped (`wait absent`). If the watch has ended, start it again first and follow how it ends (if it keeps running, you are working). Then, for `request --wait`, request again once. If the same `exit=1` line comes again, follow the exit-code-1 table in section 5 of `C:\home\maz\git\areka\doc\impl-watch.md` |
| `return` | `exit=3`, `not applied: not the holder of that desk` / `not applied: holds no desk to return` | The desk is no longer yours (e.g. the record was cleared). Do not return it again; tell one line and continue |
| `return` | `exit=3`, `not applied: a running load test returns test and sole together` | Call `return --id <ID>` again without `--desk` |
| `loadrunning` | `exit=3`, `not applied: the test desk or the sole desk already has a holder` / `not applied: a merge request is waiting; ...` | You did not become the holder. Tell one line and wait for the developer's instruction without recording that measurement |
| `leave`, `merged`, `return`, `cancel`, `loadrunning` | `exit=1`, other than the two rows below | Tell the stderr line as is and follow the exit-code-1 table in section 5 of `C:\home\maz\git\areka\doc\impl-watch.md`. If still broken, stop the desk steps for this run and keep it in the final report |
| any | `exit=1`, `state.lock is busy ...` | Call once more right away (the exe already waits 10 seconds before refusing; do not wait on the skill side). If it repeats, stop the desk steps for this run and keep it in the final report |
| any | `exit=2` | Usage error, i.e. an error in this skill's text. Stop the desk steps for this run and keep it in the final report |

- Restarts and re-submissions happen once each, even when two waits end back to back for the same event. A second one ending in `already running` is harmless.
- Read endings by their output text. Your memory of "is this my watch / wait / request" decides only the own-or-leftover split of `already running` and `a different desk request is already waiting`.

**Removing a leftover watch**: a leftover watch from an earlier session keeps holding this id's watch lock until its next poll (every second) sees that its record is gone after `leave`; an immediate restart would hit that lock. So remove, wait and restart in one background Bash, and wake the session only once at its end:

```bash
"$AREKA_IMPL_WATCH_HOME/areka-impl-watch.exe" leave --id <ID> 2>&1; sleep 3; "$AREKA_IMPL_WATCH_HOME/areka-impl-watch.exe" watch --id <ID> --repo <R> --name <feature> 2>&1; echo "exit=$?"
```

- `sleep 3` is three poll intervals. Read only the last `exit=` and the watch lines (not the `leave` line). Remember this run as the current watch.
- This `leave` does not count as ending participation (only the run-end `leave` does).
- If this one-liner ends in `already running` again, do not repeat it; stop the desk steps for this run and keep it in the final report.

### What the conversation remembers

- Desk steps `on` (`id`, `repo`) or `off` (reason).
- The run id of the current watch: the last watch run started (including the leftover-removal one-liner). An `exit=3` of an ended watch is handled only when it is the current watch; endings of older watches are read and ignored.
- Stop state (none / stop requested / stopped), the exclusive-test desk (none / waiting / held) and the sole desk (none / waiting / held).
- Which subagent (or Manual-mode step) a desk request is for, so the turn goes back to it, and the subagents still waiting for that desk behind it (Desk timing 3).
- Whether participation has ended (after the run-end `leave`; the `leave` inside the leftover-removal one-liner does not count).
- The app's state is the source of truth. If this memory is lost, the preflight and the ending table are enough to recover; only the own-or-leftover split of `already running` and `a different desk request is already waiting` is lost, and then treat it as a leftover.

### Desk timings (Autonomous and Manual)

The execution steps point here as "Desk timing N". Every command uses the call form above. While desk steps are `off`, skip all of them.

1. **End of Preflight**: run the desk preflight. On `desk: skip ...`, follow its bullet above and go on without the desk. On `desk: id=<ID> repo=<R>`, before the first task start the watch in the background:
   ```bash
   "$AREKA_IMPL_WATCH_HOME/areka-impl-watch.exe" watch --id <ID> --repo <R> --name <feature> 2>&1; echo "exit=$?"
   ```
2. **Before each task**:
   - If a stop request has come, do not start the next task; go to timing 4.
   - Hand the task over (dispatch, or in Manual mode start it) without requesting a desk, even when it contains a first-row step (UI tests) or a second-row step (load test): no desk is held or requested while implementing or preparing. The implementer stops before such a step and asks for the desk (timing 3); before a load test it first finishes the preparation (e.g. building what the measurement uses).
   - **Waiting rule** (while a desk request of timing 3 or 6 waits for its turn): first tell one line `排他テストの机の番待ち` (`負荷テストの机の番待ち` when waiting for `--desk test,sole`). Then, yourself or through a subagent, do not build, do not test and do not start implementing another task: a session that waits for the exclusive-test desk counts as stopped, and another session may be measuring. Reading, writing documents and studying the next task may go on; when there is nothing of that kind to do, end the turn.
3. **Desk requests and turns**:
   - Before any desk request (timing 6 included), wait until every subagent that is building or testing has finished that work.
   - When a turn comes (`granted test` or `granted test,sole; stopped: ...`, timing 6 included) and your watch has ended, start the watch again before the run starts. The turn normally clears the earlier stop request; if one is still pending, the new watch ends at once with `stop requested by <X>`: do the run, then follow timing 4.
   - Implementer or debugger returns `NEEDS_CONTEXT` with `MISSING: exclusive-test desk: <what>`: request `--desk test --purpose "<what>" --wait` in the background. On `granted test`, tell the same subagent to continue (SendMessage) with the line `The exclusive-test desk is held.`; if it cannot be continued, re-dispatch with the original prompt and that line added.
   - `MISSING: load-test desks: <what>`: the same with `--desk test,sole --purpose "<what, roughly how many minutes>"` and the line `The exclusive-test desk and the sole desk are held.`
   - As soon as the subagent holding a desk comes back, with `DESK_RUN_DONE: <result>` or any other answer, pass or fail, run `return --id <ID>` in the foreground. Never keep a desk while fixing. If the run was red, tell the same subagent to continue fixing without the desk (SendMessage; re-dispatch only if it cannot be continued); the rerun asks for the desk again through `MISSING`. Each red run costs two round trips.
   - One desk request at a time: a `MISSING` that comes while a request or a held desk is already for another subagent is not requested yet (a same-set request would be accepted without a turn of its own); remember that subagent as waiting, and request for it right after the first one's `return`.
   - These requests, continuations and re-dispatches count neither as the one `NEEDS_CONTEXT` re-dispatch nor as an effort escalation.
   - Manual mode (the main conversation runs the task): request the exclusive-test desk right before a first-row step, and the load-test desks right before a measurement, after its preparation is done. Run the step (for a load test, only the measurement) once after the turn comes, and `return` as soon as the run ends, pass or fail; fix without the desk and request again before rerunning.
4. **Stop request** (watch `stop requested by <X>`):
   - If a desk request that contains the exclusive-test desk is waiting: do not call `stopped`. You already count as stopped; keep waiting for the turn under the waiting rule of timing 2, and leave the watch ended until the turn comes (timing 3).
   - Otherwise, if a task is in progress: carry it through implementer → review → verification → `[x]` → commit; never cut a running test or subagent. A UI test inside that task still takes the exclusive-test desk through timing 3. For a load test inside it, request the load-test desks the same way, without calling `stopped --wait` first, once the task has reached its measurement (the implementer returned `MISSING: load-test desks`, or in Manual mode the preparation is done). This is only for the task in progress: start the next task after the resume, even if it contains a load test.
   - At that commit boundary, unless a turn has cleared the stop request (the watch started again at that turn is still running), `return` the exclusive-test desk if you hold it, then run `stopped --id <ID> --wait` in the background and tell one line `負荷テストのために止まった（停止要請: <X>）`. If no desk request is waiting and no task is in progress, you are already at the boundary: do this at once.
   - While you are stopped, the waiting rule of timing 2 applies (without its one line), and no implementer subagent is dispatched or continued.
5. **Resume**: per the ending table. On `resumed`, start the watch again, then go on to the next task without waiting for developer input.
6. **Step 4 (final validation)**: before it, confirm you are not stopped (no stop request pending) and hold no desk; otherwise finish timing 3 or 4 first. Then call `/kiro-validate-impl` without a desk: the touched-crate tests, the compile check and the judgment checks need none (in pasta a full test run by exception is not a first-row step either). When it reaches a first-row step (a smoke boot on the real desktop), request `--desk test --purpose "kiro-validate-impl <feature>" --wait` in the background (waiting rule of timing 2, turn rule of timing 3), run only that step after `granted test`, and `return --id <ID>` at once when the step ends, whatever the result. Do not give a first-row step to a validator subagent unless the desk is held. NO-GO remediation runs without the desk.
7. **Run end**, any end of the run (GO, NO-GO stop, MANUAL_VERIFY_REQUIRED stop, STOP_FOR_HUMAN, missing debug report stop, BLOCKED, developer abandon, or all tasks BLOCKED): run `leave` in the foreground (it also drops any desk and request you still have). An `exit=3` of a watch or wait that ends after it needs nothing. While waiting for completion approval the session is not a participant.
   ```bash
   "$AREKA_IMPL_WATCH_HOME/areka-impl-watch.exe" leave --id <ID> 2>&1; echo "exit=$?"
   ```
8. **`exit=3` of the watch or the turn wait while holding the exclusive-test desk or the sole desk**: do not start the next run; start the watch, request the same desks again, and continue only after the turn comes.
9. **Only when the developer says to record a load test that is already running**: `loadrunning --id <ID> --repo <R> --purpose "<what>"` in the foreground, and `return --id <ID>` when it is done.

**Test commands for the reviewer**: give the reviewer a first- or second-row step in `TEST_COMMANDS` / `SMOKE_COMMANDS` only if the main conversation holds the exclusive-test desk (or both desks) at the time of that handoff. Normally leave those steps out; the reviewer reads the evidence of the implementer's desk-held run (`DESK_RUN_DONE`). When you hold no desk at that handoff, add this sentence to the reviewer prompt (`kiro-review` stays unchanged): `Do not run UI tests or load tests; the controller holds no desk for them now, so read the implementer's DESK_RUN_DONE evidence instead.`

**Two sentences for the implementer and the debugger**: on every dispatch (re-dispatches included), append them verbatim to the end of the prompt. While desk steps are `off`, append only the first: no desk exists this run, so UI tests and load tests go ahead without one. The templates stay unchanged.
- `Do not run areka-impl-watch.exe; the controller owns the desk commands.`
- `Run a UI test (standing up areka, a ghost or a window on the real desktop, SSP real-machine checks included, or operating the desktop with SendInput or computer-use) only when this prompt says the exclusive-test desk is held, and a load test (quiet-CPU measurement, deliberate CPU-load reproduction, timing comparison) only when it says the exclusive-test desk and the sole desk are held; cargo test --all, crate tests and --ignored tests that show no window and measure no load (memory drawing, CLI, network), runs that only observe memory size, clippy, format checks and builds need no desk. If the task needs a desk that is not held, stop before that step and report NEEDS_CONTEXT with "MISSING: exclusive-test desk: <what>" or "MISSING: load-test desks: <what and roughly how long>". Before you ask for the load-test desks, finish all the preparation, including every build the measurement uses; once they are held, do only the measurement. When a desk is said to be held, run the step that needs it once and come back at once, pass or fail: even when it is red, do not fix and rerun while holding the desk, but report NEEDS_CONTEXT with "DESK_RUN_DONE: <result summary>".`

### Never

- Never set, change or rewrite `AREKA_IMPL_WATCH_HOME`: no `/c/...` conversion, no `cd`, no `AREKA_IMPL_WATCH_HOME=...` prefix before a command. Use the inherited value as is.
- Never build, copy or replace the exe during desk steps. Never edit or delete files under the desk folder by hand.
- Never stop another session's watch or wait processes (no `kill` by guess). Leftovers are removed from the record with `leave` / `cancel` and end on their own.
- Never call `clear` (the whole-state clear).
- No polling, no timed loops, no periodic `status`. In the normal flow read neither `status` nor `status.md`; the session wakes only when a wait command ends.
- One line to the developer per desk event. Waiting for a desk turn or for a resume is not a stop for approval.

### When the exe is missing (`desk: skip no-exe`)

Point the developer at the install tool. It lives in the areka repository (not in pasta), so write its fixed absolute path:

```
pwsh -NoProfile -File C:\home\maz\git\areka\tools\impl-watch-install.ps1
```

Add that it should be run in an areka working copy that has taken in the latest default branch. The skill only shows this command and never runs it.

## Critical Constraints
- **Out-of-scope findings go to the completion inventory, not to chips**: when implementation, review, debug or validation finds a problem outside the current spec (another crate's flaky test, an unrelated bug), do NOT call the harness `spawn_task` chip tool. Record it in `## Implementation Notes` of tasks.md; `/kiro-complete`'s opening inventory tickets it with `/kiro-discovery` (brief.md + roadmap row). Chips make the developer click and instruct each one and never reach the roadmap (developer, 2026-10-04).
- **Strict Handoff Parsing**: Never infer implementer `STATUS` or reviewer `VERDICT` from surrounding prose; only the exact structured fields count
- **No Destructive Reset**: Never use `git checkout .`, `git reset --hard`, or similar destructive rollback inside the implementation loop
- **Selective Staging**: NEVER use `git add -A` or `git add .`; always stage explicit file paths
- **Bounded Review Rounds**: Max 2 implementer re-dispatch rounds per reviewer rejection, then debug
- **Bounded Debug**: Max 2 debug rounds per task (debug + re-implementation per round); if still failing → BLOCKED
- **Bounded Remediation**: Cap final-validation remediation at 3 rounds

## Output Description

**Autonomous mode**: For each task, report:
1. Task ID, implementer status, reviewer verdict
2. Files changed, commit hash
3. After all tasks: final validation result (GO/NO-GO)

**Manual mode**:
1. Tasks executed: task numbers and test results
2. Status: completed tasks marked in tasks.md, remaining tasks count

**Format**: Concise, in the language specified in spec.json.

## Safety & Fallback

### Error Scenarios

**Tasks Not Approved or Missing Spec Files**:
- **Stop Execution**: All spec files must exist and tasks must be approved
- **Suggested Action**: "Complete previous phases: `/kiro-start`, `/kiro-design`, `/kiro-spec-tasks`"

**Test Failures**:
- **Stop Implementation**: Fix failing tests before continuing
- **Action**: Debug and fix, then re-run

**All Tasks Blocked**:
- Run Desk timing 7 (`leave`), then stop and report all blocked tasks with reasons
- Human review needed to resolve blockers

**Spec Conflicts with Reality**:
- If a requirement or design conflicts with reality (API doesn't exist, platform limitation), block the task with `_Blocked: <reason>_` -- do not silently work around it

**Upstream Ownership Detected**:
- If review, debug, or validation shows that the root cause belongs to an upstream, foundation, shared-platform, or dependency spec, do not patch around it inside the downstream feature
- Route the fix back to the owning upstream spec, keep the downstream task blocked until that contract is repaired, and re-run validation/smoke for dependent specs after the upstream fix lands

**Task Plan Invalidated During Implementation**:
- If debug returns `NEXT_ACTION: STOP_FOR_HUMAN` because of task ordering, boundary, or decomposition problems, stop and return for human review of `tasks.md` or the approved plan instead of forcing a code workaround
