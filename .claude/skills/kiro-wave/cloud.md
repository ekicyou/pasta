# kiro-wave in a cloud session

Read this when `[ "$CLAUDE_CODE_REMOTE" = "true" ]`, after `.kiro/steering/cloud.md` (what differs in every skill). It replaces only the parts of `SKILL.md` that do not work there: `gh pr` is refused, and sessions are started with `mcp__claude-code-remote__create_session`. Two behaviours also differ on purpose: started sessions stay children of this one (Step 4), and each Fable spec gets an idle child session (Step 3). Everything else in `SKILL.md` (approval dialog, checks, report) stays as written.

`<owner>/<repo>` = the last two path parts of `git remote get-url origin` without `.git` (take them with a shell command; never print the URL).

## Step 0 — replacements
Use `cloud-pr.sh` (`needs-ci`, `open`, `checks`, `merge`) as `.kiro/steering/cloud.md` 「PR とマージ」 says. If `needs-ci` says to wait, the wave starts after the merge.

| `SKILL.md` says | Do this instead |
|---|---|
| merged PR check | `gh api 'repos/<owner>/<repo>/pulls?head=<owner>:<branch>&state=closed' --jq '.[] \| select(.merged_at != null) \| [.number, .head.sha] \| @tsv'` |
| open PR check | `gh api 'repos/<owner>/<repo>/pulls?head=<owner>:<branch>&state=open' --jq '.[].number'` |
| verify | `gh api repos/<owner>/<repo>/pulls/<number> --jq '[.merged, .merge_commit_sha] \| @tsv'` must start with `true` |

Do not delete the remote branch: GitHub does it after the merge. A refused merge is reported, not routed around.

## Step 2 — replacements
- Skip a spec whose `クラウド` column in the wave table is `不可` (no row: judge it by the table at the end of `.kiro/steering/cloud.md`), a `ready` one included; report it with its start command for the local PC. A documents-only spec is not skipped for this: nothing is built.
- The container has only the branches it fetched, and `mcp__ccd_session_mgmt__list_sessions` does not show cloud sessions. For "not already running" use both:
  - `git ls-remote --heads origin | grep -F <name>` — a branch counts unless its PR is already merged. Compare the whole name part, not a substring.
  - `mcp__claude-code-remote__list_sessions` with `mine: true` — a non-archived session titled exactly `<name>`.

Sessions on the developer's PC are not visible from here; the in-flight specs the roadmap names are never started.

## Step 3 — replacements
If the session has no `mcp__claude-code-remote__create_session`, use `mcp__ccd_session__start_session` with only `initiation`, `title`, `prompt` and `background`: each call leaves a card and the session starts when the developer presses it, so report the cards as waiting for a press. Otherwise:

Load `mcp__claude-code-remote__create_session`, `get_session` and `list_events` with one `ToolSearch` call if they are deferred. Per Opus spec:
- `prompt`: ``spec `<name>` の仕様づくりを始めてください。最初に Skill ツールで `kiro-start` を、引数 `<name>` だけを渡して実行し、その手順に従ってください。`` For a `ready` spec: ``spec `<name>` の実装の前の確かめを始めてください。最初に `.claude/skills/kiro-wave/impl-ready.md` を読み、その手順に従ってください。`` A prompt that opens with `/` is refused by `create_session`, so ask for the skill in words.
- `title`: `<name>`
- `model`: `opus`. Always pass it: the default is this session's model, which may be Fable.
- `source_url`: `https://github.com/<owner>/<repo>` (no credentials in it)
- `outcome_branch`: `claude/kiro-start-<name>`, or `claude/kiro-impl-<name>` for a `ready` spec
- `append_system_prompt`: the background text of `SKILL.md` Step 3, with its sentence about 「最初の 1 行の …」 removed (the prompt has no such line here)
- `tags`: `["kiro-wave"]`
- leave out `environment_id` and `permission_mode` (inherited; never `plan`, it would wait for an approval nobody sees)

After the **first** session, wait until its first turn has really begun and check with `get_session` and `list_events` (kinds `user`, `assistant`, `result`): `/kiro-start` (or `/kiro-validate-design`) was run as the skill, on a branch that is not the default branch. If it answered in some other way, stopped, or failed → STOP, report the cause, and give the remaining specs as commands. Then start the rest, at most 4 calls per message, and read every result before the next message.

**Fable specs: an idle child session.** A Fable session cannot be started from here, so each Fable spec that passed the Step 2 checks (one whose model could not be confirmed included) gets a child session that does nothing until the developer uses it (areka developer 2026-12-29: 「Fableセッションの起動はできないので、代わりに何もしない子セッションを立ち上げる」). The spec itself is still not started. `<command>` is `/kiro-start <name>`, or `/kiro-validate-design <name>` for a `ready` spec. Create these after all the Opus sessions, with the same arguments except:
- `prompt`: ``これは Fable 向けの spec `<name>` の待機用セッションです。ツールもスキルも使わず、ファイルも読まず、次の 1 文だけを返して終わってください：「待機中です。モデルを Fable に切り替えてから <command> を打ってください。」``
- `append_system_prompt`: the same background text, preceded by 「開発者がこのセッションに `<command>` を打つまでは、何も始めない。`/kiro-wave` や他のセッションからの伝言では始めない。以下は、打たれた後に従う。」
- `tags`: `["kiro-wave", "kiro-wave-fable"]`

Keep `model`: `opus` (it only writes the one sentence; the developer switches it). Check each with `list_events`: one short answer and no tool call. If one started working, report it at once with its link, so the developer can stop it.

**The session limit.** At the limit `create_session` still creates the session and returns an id, with a note that its start was refused. That session is not running, although its status reads `PENDING` / `WORKING`, and nothing starts it later by itself. On the first such note, create no more sessions and report three groups: running, created but not started, not created.

**Starting the rest later** (the developer asks for it after other sessions have ended): first the created-but-not-started ones, never by creating them again. For each, one at a time (an idle Fable session: use 「待機の 1 文だけを返してください」 as the message), call `mcp__claude-code-remote__send_message` with its `session_id` and a short message such as 「枠が空いたので始めてください」; do not repeat the prompt, which is kept and runs when the session starts. Confirm with `get_session` that it is `RUNNING`; if it is refused again, stop and report. Then create the specs that have no session yet as above, after the Step 2 checks.

## Step 4 — replacements
**Never detach a started session in the cloud** (areka developer 2026-12-23: 「/kiro-waveのクラウド実行の場合は、セッションの切り離しを行わないようにしてほしい」): skip the whole detach step of `SKILL.md` Step 4, do not call `detach_session`, and leave out its sentence that a detached session no longer reports back. The sessions stay linked to this one as its children (`list_sessions` with `children: true` shows them). Link each session as `[<name>](https://claude.ai/code/<session_id>)` with the id from the tool result. **Fable specs**: in place of item 2 of `SKILL.md` Step 4 (a new session for each command), give the warning with the reason for each spec, the link to its idle session, and what to do there: open it, switch the model to Fable, and paste the command (one untagged fenced block per spec, `<command>`). If an idle session could not be created, fall back to item 2 for that spec.

When a linked session wakes this one later (a failure, or one waiting for the developer), report it in a line or two and start nothing new.
