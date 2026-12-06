---
name: kiro-next
description: 'Roadmap inventory ("棚卸") and next-wave planning for the pasta Kiro workflow, run after main has advanced. Syncs the harness worktree branch with remote main, identifies in-flight specs and reserves the files they touch, re-measures against current main only the briefs the current wave and the next three waves need or the diff since the previous inventory touched (a few subagents; a brief gets a "棚卸の再測定" section only when something changed), applies trivial doc/comment/path fixes immediately, splits oversized specs, promotes brief-less backlog items into briefs, builds a strict dependency tree, ranks its head specs (descendant count → kind bug/feature → filing order), picks up to 8 mutually non-overlapping specs as the next wave and outlines the next three waves after it (ending at /release when it comes earlier), rewrites .kiro/steering/roadmap.md (and stale bits of product.md), commits on the worktree branch WITHOUT pushing, and reports the wave as a Fable/Opus /kiro-start code block. PR creation and squash merge happen only behind an explicit developer approval gate. Use when: /kiro-next, 棚卸, mainが進んだので棚卸, 次のウェーブ, next wave. DO NOT USE FOR: starting a spec (use /kiro-start), filing one new idea (use /kiro-discovery), completing a spec (use /kiro-complete).'
disable-model-invocation: true
allowed-tools: Bash, Read, Write, Edit, Glob, Grep, Agent, SendMessage, WebFetch, ToolSearch, AskUserQuestion
argument-hint: '[extra instructions]'
---

# kiro-next — roadmap inventory and next wave

<instructions>

## Core Task
Run one full roadmap inventory ("棚卸") on the current harness worktree branch and propose the next parallel wave. The developer's standing instruction is fixed and is the default behaviour of this skill (no arguments needed):

1. main has advanced → inventory the roadmap and re-measure the specs the diff and the next waves call for (lightweight scan, developer 2026-10-24: 「もう少し軽量スキャンでやれないか」 — Steps 2–3).
2. Apply roadmap-listed trivial fixes (no brief needed) immediately and close them.
3. Of the items that exist only in the roadmap (no brief), launch briefs for those that warrant one; adjust granularity: fold small specs (bugs above all) into a spec that touches the same place while the result stays within 30 tasks, and split specs whose load is too high (areka developer 2026-12-06: 「30タスク相当を超えない範囲で、バグなどのまとめられそうな仕様はまとめてしまってよい」; pasta follows the same rule).
4. Build a strict dependency tree, rank its head specs, and pick at most 8 as the next wave — only from specs inside the current goal (the next release milestone the roadmap sets). Specs beyond the goal never enter the wave. When the current goal has no spec left and can be released, the wave is `/release <X.Y.Z>` instead (Step 6 release gate). After the current wave, outline the next three waves of the same goal as start commands too (current wave → next 1, 2, 3), ending at `/release <X.Y.Z>` when it comes earlier (developer 2026-10-24: 「/releaseを最終とする、最大３ウェーブ先まで開始コマンドを作るようにしてほしい」「今のウェーブの開始コマンド→次の３ウェーブの開始コマンド、にしてほしい」).
5. Keep only live milestones in the roadmap: fold released milestones and emptied groups (Step 7).
6. Report the wave in the fixed code-block format, split into Fable and Opus (or the `/release` block), followed by the outlined waves in the same block.

`$ARGUMENTS` (optional) carries extra developer instructions for this run; they override the defaults where they conflict.

## Communication Language
- **Think in English.** All internal reasoning, planning and subagent prompts are English.
- **Every developer-facing message uses the session's console language and persona** (the language/persona configured for the session; fall back to Japanese). This includes progress notes, questions, the final report and the approval gate. Reports are always Japanese-side, even right after reading English subagent reports.
- Text written into project files (briefs, roadmap, steering) uses the spec language (`spec.json.language`; this repository: Japanese) in plain everyday words — no project jargon, no abbreviations; cite code by "what it is" plus path.
- Refer to specs by name. `#数字` only as `PR#123`.

## Hard Rules
- **Never on the default branch.** If the current branch is the repository default branch, STOP and ask the developer to re-run inside a harness worktree.
- **No push, no PR, no merge without the approval gate (Step 11).** Commits stay local on the worktree branch.
- **Never touch files reserved by in-flight specs** except the allowed overlaps (Step 6).
- **Never print the remote URL** (it may carry a token). Mask with `sed -E 's#https://[^@]*@#https://***@#'`.
- **Preserve line endings per file.** Briefs are CRLF; `.kiro/steering/*.md` may be LF. Check each file with `file` before editing. git-bash `sed -i` strips CR — use the Edit tool, `perl -pi`, or Python with `newline=''`. Verify with `file` and by counting `b'\r\r'` / lone `\n`.
- **Git Bash has no `$TMPDIR`.** Always use the absolute scratchpad path in POSIX form for temp files.
- **Never run `cargo` for this skill** unless a step says so; the inventory is Markdown work (Grep/Glob/Read only for measurement). Heavy builds pollute other sessions' work.
- Do not use `spawn_task` chips for out-of-scope findings; they become briefs or roadmap backlog items here.

## Step 0 — Resolve context
- Repository root = current worktree. Steering: `.kiro/steering/` (`product.md`, `tech.md`, `structure.md`, `workflow.md`, `roadmap.md`). Specs: `.kiro/specs/` (completed under `completed/`). Default branch from `git symbolic-ref refs/remotes/origin/HEAD` (fallback `main`).
- Scratch directory = the session scratchpad (never `/tmp`, never `C:\`).
- Load memory relevant to inventories: parallel-spec report format (Fable need flagged at the top), merge-without-waiting-CI, line-ending notes.
- **Session title** (developer 2026-10-17: 「スキル名を『{リポジトリ名}棚卸』としてください」): first thing in Step 0, rename this session to `<repo>棚卸`, where `<repo>` is the main checkout's folder name (`basename "$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")"`, the same `R` as the desk step below, e.g. `pasta` → `pasta棚卸`). Call `mcp__ccd_session_mgmt__set_session_title` with `session_id` = `self` (load it with `ToolSearch` `select:mcp__ccd_session_mgmt__set_session_title` if deferred). Skip silently when the title already matches; if the tool is missing or the rename is declined, say so in one line and go on.
- Clear this repository's desk records once (last item of Step 0, before the sync in Step 1 and before any inventory work). At inventory time nobody works in this repository, so leftover records of dead sessions are removed here. Run this one Bash call in the foreground, exactly once:

```bash
R=$(basename "$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")")
if [ -z "$AREKA_IMPL_WATCH_HOME" ]; then echo "desk: skip no-home"
elif [ ! -f "$AREKA_IMPL_WATCH_HOME/areka-impl-watch.exe" ]; then echo "desk: skip no-exe"
elif ! [[ "$R" =~ ^[A-Za-z0-9._-]{1,100}$ ]]; then echo "desk: skip bad-name $R"
else "$AREKA_IMPL_WATCH_HOME/areka-impl-watch.exe" clear --repo "$R" 2>&1; echo "exit=$?"; fi
```

  - Reading the result: `exit=0` → relay the output's one line as is (`cleared repo=<name>; left: <ids>` or `left: none`). `desk: skip …`, `exit=1` (including a refused environment variable or home folder), or `exit=2` (an exe that does not have `clear --repo` yet) → tell the developer one line and continue the inventory. In no case does this step stop the inventory.
  - Never call the full `clear` (no arguments) and never touch another repository's records. Do not start `watch` (do not become a desk participant) and do not read `status`.
  - If the owner of a cleared record was in fact still running, that session's own desk rules re-establish its watch and apply again; this step adds no rule of its own.

## Step 1 — Sync with remote main
1. Call `mcp__ccd_host__sync_with_base_branch` (base = default branch).
2. If it refuses (e.g. credentials in the origin URL), do it yourself: `git fetch origin <default>` (masked output) → `git merge --ff-only FETCH_HEAD`; if the branch has its own commits, `git merge origin/<default>`. Resolve conflicts yourself; never force.
3. Verify: `git ls-remote origin refs/heads/<default>` equals the merge base you expect (no more than the local branch's own commits ahead). Record the base SHA (`<BASE>`) for every section heading below.

## Step 2 — Lightweight scan
- **Start with the scan script** (developer 2026-10-24: 「スクリプトの力も借りてトークン消費を抑えられないかな」). The skill's scripts live in its own folder, `<skill dir>/scripts/` (`<skill dir>` = the folder of this SKILL.md; developer 2026-10-24: 「スキルは原則ポータブルに作ってください。スクリプトがあるならスキルフォルダにおいてね」). Run `python -I <skill dir>/scripts/scan.py --out <scratch>` at the worktree root. Its output gives the previous and current base, the landed specs, branches whose names match an unfinished spec (in-flight candidates), the current goal and its unfinished specs, the ledger-vs-folder check and the `[x]` rows to fold, counts, the roadmap headings with line ranges, and the specs to re-measure with a reason each; it writes `<scratch>/diff-files.md` and `<scratch>/facts-<spec>.md` (the files each picked brief names: tracked or not, lines, changed). Use these instead of hand listing; do by hand only what the output flags or cannot know. `--self-test` checks the script.
- `.kiro/steering/roadmap.md` is the single ledger (~120 KB in 2026-10). Do not read it whole. First list its headings (`grep -n '^#' .kiro/steering/roadmap.md`), then read only: 概要 / 運用ルール / 前提として確定している方針 / 完了フェーズ（要約）/ the milestone sections of the current goal and the next one / the previous 棚卸 section / `## Specs (dependency order)`. Read a Phase section, `バックログ` or another long section only when a spec in the current or the next three waves or a landed spec belongs to it, or when its text must change.
- **Fast path** (wave advance): when everything in the previous wave landed, nothing new was filed or decided in the roadmap since `<PREV>` (the diff under `.kiro/steering/` and `.kiro/specs/*/brief.md` comes only from the landed specs and their completion), and the previous inventory outlined the next waves (`### その先のウェーブ`), the inventory only advances: re-measure the specs of the outlined next wave, re-check its 入る条件, shift the outline by one, and skip Step 5 unless the re-measurement asks for a split. Say in the report that the fast path was used.
- **In-flight specs**: start from the scan's "in flight?" line (a name match only); confirm each with `git log --oneline -3 <branch>` and whether its spec folder is still unfinished. For each in-flight spec branch (other worktrees, recent `origin/claude/*` branches not yet merged): `git diff --name-only <default>...<branch> | grep -v '^\.kiro/'` → save to `<scratch>/inflight-files.md`. Also read each in-flight spec's brief/design for files it still plans to touch. All of these are **reserved**. A spec whose branch is already merged is not in flight.
- Determine the inventory date (today) and whether a previous "棚卸（YYYY-MM-DD）" section exists to supersede.
- **Current goal**: find the roadmap's milestone sections (e.g. `## 0.4.0 までの道筋` and the goal set for the version after it). The current goal is the nearest unreleased milestone (unreleased = no tag `vX.Y.Z` on origin: `git ls-remote --tags origin refs/tags/vX.Y.Z` prints nothing); its scope is the set of specs its section lists (in its table or text). Record that scope and the section's own order and priority marks (e.g. 高優先度). If no milestone is set, note "ゴール未設定" for Step 10 and treat every unfinished spec as in scope.

## Step 3 — Parallel re-measurement (subagents)
1. Write `<scratch>/remeasure-common.md` (template below).
2. **Pick the specs to re-measure** (unfinished, not in flight). Only these; every other spec carries its last measurement forward untouched:
   - every spec of the current goal (the scan's "re-measure" list) — together they fill the current wave and the next three waves (the goal gate keeps beyond-goal specs out); drop a goal spec only when it cannot enter the current or the next three waves, and say why;
   - fillers only when the roadmap names a version-free group (Step 6 goal gate) and seats stay empty: run this second pick after the goal reports are in, take the fillers in the Step 6 sort order, enough for the empty seats plus a few spares. No empty seat → no filler is re-measured.
   - Beyond-goal specs are never re-measured here; they are re-measured when their goal becomes the current one. With no goal set ("ゴール未設定"), the scan picks every unfinished spec.
   Give each group prompt the paths of its specs' `<scratch>/facts-<spec>.md`. Partition them into groups of ~6 following the Phase sections of the roadmap; ≤ 6 specs → one group. Every picked spec in exactly one group — check the count adds up. List the picked specs and the reason for each in `<scratch>/results.md` before launching.
3. Launch the groups **in one message, in the background** (`Agent`, `model: "opus"`), plus the fixes agent only when `leftovers.py` says so (below). Each group prompt = "read the common file and follow it" + its spec list + 3–5 lines of focus (which landed specs changed its premises, which in-flight branches touch its files, near-cap files, suspected splits). Expect two agents on a normal run; more than four means the pick was too wide — recheck it.
4. As each report arrives, append a compact summary to `<scratch>/results.md` (name | kind | size | model | head? | blocking overlaps | split). Do not keep raw reports in context.
5. If agents die (e.g. HTTP 429) and the developer says resume: run `git status` and `grep -l '棚卸の再測定' .kiro/specs/*/brief.md` to detect partial writes, then relaunch the same prompts.

**Common instruction template** (fill `<…>`):
```
# Common instructions — roadmap inventory re-measurement
Worktree: <path> (run everything here). Base: <default> <BASE> (<date>). Previous inventory: <date of the previous 棚卸 section>. Specs landed since then: <list> (see .kiro/specs/completed/<name>/).
In-flight specs (NOT candidates; their files are reserved): <list with one-line notes>. Changed files: <scratch>/inflight-files.md. Also read their briefs for planned files.
Read first: only these sections of .kiro/steering/roadmap.md — <line ranges of 運用ルール, the current goal's milestone section and the boundary strategy of the Phases the assigned specs belong to> — not the whole file; each assigned brief (and requirements/design/tasks if present); each spec's <scratch>/facts-<spec>.md. A brief's latest "棚卸の再測定" section is the baseline; older ones are history.
Files changed since the previous inventory: <scratch>/diff-files.md (`git diff --name-only <PREV>..<BASE>`).
LIGHTWEIGHT RULE: verify only claims the landed specs or the changed files could have moved; do not re-verify what the baseline already established.
For EACH spec: (1) verify the brief against current main with Grep/Glob/Read and git log/diff only — no cargo, no heavy commands; note stale claims and what landed specs already did. (2) touched source files on main (mark new files; note files near 1,000 lines with wc -l). (3) size in tasks (cap 30); if >30 propose a concrete split (names, boundary, files per half) — never re-split a spec already carved once just for barely crossing 30. Fold candidates: other unfinished specs (bugs above all) whose fix lands in the same files or function as this spec, inside the current goal (or a goal-free bug whose files this goal spec touches anyway), not held or closed, and whose merged size stays ≤ 30 — name host and folded spec, the shared files and the merged size. (4) dependencies: functional (unfinished only) and file overlap with other unfinished specs including in-flight ones (any shared source file blocks the same wave; same-page different-section manual edits are allowed). (5) kind: バグ / 機能 / 文書 / 基盤, with one-phrase evidence (bug = wrong current behaviour; 機能 = new capability; also mark "developer asked for it" when the brief cites the developer's request as origin). (6) requirements model: Opus by default. Fable ONLY when BOTH hold: (i) a hard-to-reverse foundation decision — new DSL syntax/semantics, a persisted data format, or a public Lua API contract that existing ghosts or later specs will build on; AND (ii) that decision is still deep: three or more interlocking open questions with no recommendation yet, or a canon (Ukagaka/SSP/SHIORI) ambiguity the docs do not settle, or timing/concurrency semantics across Rust/Lua/SHIORI. Never Fable for these alone: many crates touched, crossing the Lua/Rust boundary, large size, many agenda items, a breaking change with a clear migration path, choices already narrowed to two with a recommendation. When answering Fable, name the specific decision and which of (ii) applies; if you cannot, or it is borderline, answer Opus. (7) immediate-fix candidates (stale comments, broken paths, doc errors) with file:line — do NOT fix code. (8) Only when something changed since the baseline, write at the end of the brief.md a section "## <date> 棚卸の再測定（main <BASE>）" in Japanese plain words, ≤15 lines: 前提の変化 / 触るファイル / 規模 / 先に要るもの / 種別 / 要件定義のモデル / 分割の案 / 見つけた穴・古くなった記述. Keep only the newest re-measurement section: delete the older "棚卸の再測定" sections of that brief (git history keeps them), but carry into the new section any line of theirs that is still true and still needed (an open hole, a promise, a split plan). Never touch the brief's other sections (Problem … Constraints, 申し送り, 棚卸の分割). When nothing changed, leave the brief untouched and say "unchanged" in the return. Preserve line endings. Edit no other file. Do not commit.
Return (English, compact), one block per spec:
<name> | kind (evidence) | size | model
 touches: … | functional deps: … | file-overlap with: spec(file), … | split: … | fold: … | stale/holes: … | immediate fixes: …
Last line: "briefs written: N/M (unchanged: K)".
```

**Leftovers: script first, agent only when large.** Run `python -I <skill dir>/scripts/leftovers.py --out <scratch>/leftovers.md`. It extracts, from the specs that landed since `<PREV>`, only the sections and lines that record leftovers (Implementation Notes, 範囲外, 申し送り, リリース, deferrals; their briefs and requirements are skipped as inputs), each with file:line, and runs the mechanical checks (old `.kiro/specs/<name>/` paths of the landed specs, the completed count, and the manual's chapter count against the roadmap when both exist). When its last line says `read directly`, the controller reads that file itself, classifies each item as below, and greps steering and READMEs for wording the landed specs made stale — no agent. When it says `use an agent`, launch the agent below on that file instead of the raw spec folders.

**Fixes & brief-less agent** (only when leftovers.py says `use an agent`; read-only, may WebFetch one crate version). Read `<scratch>/leftovers.md` rather than the spec folders. Scope is the diff since `<PREV>`, not the whole repository: scan Implementation Notes, research "範囲外" and validation reports of the specs completed since `<PREV>` for orphaned leftovers and classify each as (a) trivially fixable now with exact file:line and change, (b) needs a brief (S+ or a decision that can be a requirements agenda item), (c) still blocked (developer decision / missing consumer / manual verification), or (d) already handed to a named unfinished spec; grep steering (`product.md` Phase list and 現在地, `structure.md`, `tech.md`) and `README.md` / `crates/*/README.md` for wording those landed specs made stale; grep `.kiro/specs/<name>/` paths of those landed specs in `crates/`, `book/`, `.claude/skills/`, `.kiro/`; count completed entries and brief folders; if the diff touched `book/src/SUMMARY.md`, check the chapter count against the three chapter-count checks. Classify `バックログ` items and "人手の確認が残っている項目" only when a landed spec or the diff touches them. List `.rs` files ≥ 950 lines only among the `.rs` files in the diff.

## Step 4 — Immediate fixes (controller, right away)
- Apply only class-(a) fixes: doc/comment/path/count/date corrections and wrong pointers in the roadmap. Use the Edit tool.
- Before editing a file an in-flight branch also edits, diff that branch to confirm a different hunk; if a fix lands in a reserved file, hand it to the owning spec's brief instead.
- Never "fix" anything that changes behaviour, security posture, bytes sent to SHIORI, or needs a design decision — those stay in the backlog or become briefs.
- If a fix touches `book/` or the generated skill references, run `node book/tools/gen-skill-refs.mjs` (never hand-edit generated files) and the checks in Step 8.

## Step 5 — Granularity: splits and new briefs (subagents)
- Run this step only when Step 3 reported a split, a fold or an item was classed (b). Otherwise skip it and write "なし" in the roadmap's 統合・分割・改名 and 起票 subsections.
- **Split** a spec when the re-measurement says >30 tasks and it was never carved out before (also when a human wait, e.g. an external review, would sit inside one PR). Do not split specs already carved once for barely crossing 30; mention a parallelism-only split as a developer decision instead.
- **Fold** (up to about 30 tasks runs fine in one spec): when Step 3 named a fold candidate that meets its conditions, move the folded brief into the host brief as a section "## 件 N: <what>（<date> 棚卸で `<folded>` からまとめた・種別 X）" (origin, problem with a concrete example, current state, desired outcome, open choices → add them to the host's agenda, scope, touched files, size, constraints), update the host's latest re-measurement section (merged size ≤ 30, files), `git rm -r` the folded spec folder, and in the roadmap drop its `## Specs (dependency order)` row and its mentions in other rows' Dependencies, the goal section's table row and the Phase sections, recount the counts that include it (概要, the goal section, `product.md`), record it under 統合・分割・改名 as `<folded> → <host> の件 N`, and fix the mentions in other briefs. Prefer a fold over a separate spec when the separate spec would share files with the host (same wave impossible) and so add a wave. Do not fold specs that need different requirements models (Fable vs Opus) unless the host is the Fable one.
- **Promote** backlog items classed (b). Keep (c) items in the backlog with their reason.
- Launch only the agents needed (Opus, background): one performs the splits (append "## <date> 棚卸の分割" to the original — In/Out, what moved where, order, size, files — and create the new brief), one writes the promoted briefs. House style: `# Brief: <name>`, Problem / Current State / Desired Outcome / Approach / Scope (In/Out) / Boundary Candidates / Out of Boundary / Upstream / Downstream / Existing Spec Touchpoints / Constraints, first line naming the origin (棚卸 date, split from / backlog item), and a closing measurement section (files, size, deps, kind, model, agenda). Canon claims (Ukagaka/SSP/SHIORI behaviour) must be checked with the ukagaka-docs MCP (`search_docs` takes ONE word). New briefs are CRLF and go in `.kiro/specs/<name>/brief.md`.
- Never move or delete brief folders, except the folded spec's folder in a Step 5 fold.

## Step 6 — Dependency tree and the next wave
**Edges** (strict): functional dependencies + any shared source file (other unfinished specs and in-flight specs) + the roadmap's wave order. Allowed overlaps that do NOT create edges: steering files; generated files (`.claude/skills/*/references/` regenerated by `gen-skill-refs.mjs`); different sections of the same manual page; different rows of the same table. A conditional overlap ("only if …") counts as an edge unless the wave row states a promise that removes it. Hot files the roadmap names in its 境界戦略 (currently `crates/pasta_lua/src/code_gen/element_gen.rs`, `crates/pasta_lua/pasta_scripts/pasta/act.lua`) belong to one spec per wave.
**Single-seat resources** (one spec per wave): `Cargo.lock` / `tech.md` dependency additions; `.github/workflows/release.yml` and `release.ps1` (the release-ci seat); the `release` skill (`.claude/skills/release/`) during any release.
**Excluded from the tree**: 却下・保留・据え置きの spec and `常駐 spec` (neither candidates nor counted as descendants). **Not parallelised**: specs whose core work is measurement (latency/perf/load).
**Goal gate**: only specs inside the current goal (Step 2) are wave candidates. A spec beyond the goal never enters the wave — not when it is a head, not when it has the most descendants, not when the roadmap says it may run "alongside" the milestone. The only exception is a bug the developer or the roadmap marks 致命的 (fatal). Extra developer instructions for this run do not lift the gate by themselves: if they name a beyond-goal spec, report that the milestone section must first be changed to include it (a Step 10 decision item). Beyond-goal specs still count as descendants.
- Spare seats may be filled only from a **version-free group** the roadmap names (a section or table marked 版に縛らない; the roadmap has none today, so no filler enters) and only with a **filler** that cannot increase the number of waves the current goal needs to land: it is a head; it shares no source file with the wave's goal specs (allowed overlaps aside); it takes no single-seat resource the goal uses or will need next; it is expected to finish within the wave (its upper size estimate ≤ the lower estimate of the wave's largest goal spec — the wave ends when its slowest spec lands — and no human/external wait inside it); it needs no long load run (measurement-core specs are never fillers). When unsure, leave the seat empty.
- When the current goal has no startable head (all wait on in-flight specs), the wave is fillers only (none today, so no wave); still no beyond-goal spec.
**Release gate** (areka developer 2026-10-23: 「ウェーブの対象が０本となり、リリースできるなら、/releaseを開始コマンドとせよ」):
- The current goal can be released when it has **no unfinished spec** (every in-scope spec landed, none in flight) and every last check the roadmap lists for it (its milestone section or "人手の確認が残っている項目") is recorded as done. Then the wave is the release: the start-command block holds only `/release <X.Y.Z>` — no beyond-goal spec and no other spec (the `release` skill seat; the next inventory after the tag picks the next goal). The milestone section stays until the tag exists.
- No spec left but a listed last check not done → not releasable yet: no wave (the goal gate still holds), and the check goes to the report as the developer's manual step.
**Procedure**:
1. Heads = specs with no unfinished predecessor (in-flight specs count as unfinished predecessors).
2. Descendant count = number of unfinished specs transitively depending on the head (approximate is fine; state "約").
3. Drop heads beyond the goal. Sort the rest by the goal section's own order and priority marks → descendant count desc → kind (developer-requested / バグ before 機能 / 文書) → filing order (higher in the ledger).
4. Greedily take heads from the top whose touched files do not overlap any already-taken head; then fill the remaining seats with fillers per the goal gate, in the same sort order; stop at 8.
5. For every chosen spec write its touched files and the **same-wave promises** (files it must not touch). List the in-goal heads not chosen with one-line reasons. Beyond-goal heads go on one separate "ゴールの後" line with their order only.
6. Model per chosen spec from the re-measurement (Opus by default; Fable only with the criterion named per Step 3 (6)).
7. **Outline the next three waves** (after the chosen one; in-goal only — fillers are chosen per inventory, never outlined): assume the chosen wave landed, repeat steps 1–4 on what is left, and record for each outlined wave its specs, their models and its 入る条件 (what must land first, which files it waits for). Number them from the current wave (current = 1, outlined = 2, 3, 4). Stop at the wave that empties the goal: if the goal can then be released, the next wave is `/release <X.Y.Z>`, and nothing is outlined after it (the next goal waits for the tag). If the goal needs more than three more waves, the outline ends at wave 4 without `/release`; say how many waves remain. When the chosen wave is already the release, there is nothing to outline.

## Step 7 — Write the roadmap
Edit `.kiro/steering/roadmap.md` (Edit tool or one Python script in the scratch directory; assert every anchor exists):
- **Fold** finished specs: every `[x]` ledger row and every completed Phase section collapses into `完了フェーズ（要約）` (one row per Phase: 主題 and spec names). Old wave tables and superseded 棚卸 sections are deleted (git history keeps them; nothing is archived to a separate file).
- **Live milestones only** (areka developer 2026-10-23: 「０本になったバージョンターゲットは消して整理して欲しい。生きてるバージョンターゲットが見れれば良い」): the milestone section (and its `| 順 | spec |` table) of every released version (its tag exists) and every non-version group whose specs all landed fold into `完了フェーズ（要約）` the same way, and drop out of any count line (never write a `0＋`). An unreleased milestone with 0 specs left stays (release gate).
- Replace the previous "棚卸（YYYY-MM-DD）" section with the new one: 即時修正 (what was fixed and closed, what was handed to specs), 統合・分割・改名, promotions and what stayed in the backlog (with reason), the wave and why, the Fable/Opus split, broken same-wave promises, holes found, 人手の確認が残っている項目, decisions needed. In the wave subsection `### ウェーブ（<date>）`, right after its table (first column = spec name), write the wave's start commands as the subsection's only fenced code block — a one-line caption, then the block exactly as in Step 10 item 4 (leave out an empty Fable group). The overview page (Step 8) reads the first fenced block of this subsection and shows it with a copy button (areka developer 2026-10-16 「ウェーブのコード表示をコピペボタン付きで」). `/kiro-wave` reads the same block and the table's last column (要件定義) with `.claude/skills/kiro-wave/scripts/read-wave.py` to start the wave; if you change this shape, change that script and its self-test in the same commit.
- Put the outlined waves (Step 6 procedure 7) in the next subsection `### その先のウェーブ（<date> の見込み）`, never inside `### ウェーブ（…）` (`read-wave.py` reads only the first one, so `/kiro-wave` starts only the current wave; the overview page joins the current wave's block and every block of this subsection, separated by a blank line, into one block with one copy button — its marker is `secNextWaves`). The subsection holds one line saying the waves are an outline to be re-checked by the next inventory, a table `| ウェーブ | spec | 入る条件 | 要件定義 |`, and one fenced block per outlined wave in the Step 10 item 4 form with the caption `Wave <n>（見込み）<k>本` (or `Wave <n>（見込み）リリース（<X.Y.Z> の spec は 0 本）` with `/release <X.Y.Z>`). Omit the subsection when there is nothing to outline.
- Keep the shapes the overview page reads (its markers live in `overview/roadmap-overview.strings.json`): the heading `## 棚卸（YYYY-MM-DD・main …）`, the version tables whose header starts `| 順 | spec |` (one table per version, under a `## ` heading that names the version), `## Specs (dependency order)`, and the first table of `## 完了フェーズ（要約）`. If you change one of these shapes, change the markers and the fixture in the same commit.
- Active Phase sections: updated `境界戦略` and `ウェーブ構成` (rules, the new wave row with touched files and promises, next-wave candidates, 保留).
- `## Specs (dependency order)`: unfinished specs only, in dependency order, `- [ ] <name> -- <summary>. Dependencies: <list|none>`; split notes on the original rows, new rows inserted in dependency position.
- `バックログ` minus promoted items. Update the header `概要` if the current theme changed.
- The current goal's milestone section: update each in-scope spec's status (完了 / 開発中 / this wave / waiting on what). Do not add specs to its scope yourself — scope changes are developer decisions.
- Then stale bits of `product.md` (Phase list / 現在地) and `structure.md` / `tech.md`. Grep for old wording of changed rules and for references to moved sections.
- Verify with `python -I <skill dir>/scripts/finish.py [--fold] --overview <scratch>\roadmap-overview-latest.html` and require `finish: all ok`. `--fold` deletes the `[x]` ledger rows (after you wrote their 完了フェーズ row). It checks the line endings of every changed or new file (a CRLF file stays CRLF, no CR CR), prints the wave `read-wave.py` reads (and runs its self-test when it changed), and builds the overview page (running its self-test first when `overview/` changed; a `WARN` fails the check — fix the roadmap). Also glance at `git diff --numstat`: a whole-file diff means broken line endings.

## Step 8 — Verify and commit
- If `book/`, `.claude/skills/pasta-ghost-authoring/` or `.claude/skills/pasta-lua-coding/` changed, run both and require exit 0:
  ```
  node book/tools/gen-skill-refs.mjs --check
  node book/tools/link-check.mjs
  ```
  Otherwise nothing more needs to run than `finish.py` (Markdown-only inventory).
- Commit on the worktree branch, no push: `docs(roadmap): 棚卸＝<what landed>の後の再測定・<n> 本を分割・<m> 本を起票・ウェーブ <k> 本を組む`, with a short bullet body and the required attribution trailer.
- **Overview page** (ported from areka's `/kiro-next` 2026-10-16; developer: 「html で俯瞰したい」): `finish.py --overview` (Step 7) already built it from the same roadmap content (the page carries the file's content hash, the same before and after the commit); rebuild only if the roadmap changed after that, with `pwsh -NoProfile -File <worktree>\.claude\skills\kiro-next\overview\roadmap-overview.ps1 -OutFile <scratch>\roadmap-overview-latest.html` (expect `OK wrote …`; `WARN` lines are roadmap mismatches — fix the roadmap and amend, or mention them in the report; `FAIL` means no page — report it and go on). The file stays in the scratch directory and is never committed. Read the whole generated file before publishing (the Artifact rule for files Claude did not write; the data line is long, so read it in parts), then publish it with the `Artifact` tool as a new private artifact: `file_path` = that file, `title` = `roadmap-overview-latest`, `icon` = `map`, `description` = `棚卸（<date>・main <BASE>）の時点のロードマップの俯瞰`. Keep the returned URL for the report. If publishing is refused or fails, say so in the report and go on.

## Step 9 — Memory
- Write an inventory memory in the project memory directory (base SHA, counts, wave, splits, new briefs, pending items, branch/commit) and add its one-line pointer to `MEMORY.md`; update an existing inventory memory instead of duplicating. Record any new standing rule the developer gave during the run.

## Step 10 — Report (persona language, conclusions only)
1. Immediate fixes done (and what was handed to specs).
2. Briefing: re-measured count (and why those were picked; whether the fast path was used), splits, new briefs, resulting brief count.
3. Dependency-tree summary: the current goal, its largest heads and why they were or were not taken; beyond-goal heads in one line.
4. The wave, exactly in this form (one code block, Fable first; no per-spec notes inside). Start the report section with which specs need Fable for requirements, each with the specific decision that meets the Step 3 (6) rule ("なし" if none — the usual outcome — with the next-closest candidate and why it stays Opus):
```
Wave <k>本
Fable
/kiro-start <name>

Opus
/kiro-start <name>
```
   When fillers entered spare seats (Step 6 goal gate), put them after the goal specs in the same block under the line `【割り込み（版に縛らない・<X.Y.Z> の着地を遅らせない）】`, Fable first, and add `（<X.Y.Z> <a>本＋割り込み <b>本）` to the caption. When the release gate (Step 6) holds, the block is instead exactly:
```
Wave リリース（<X.Y.Z> の spec は 0 本）
/release <X.Y.Z>
```
   When waves are outlined (Step 6 procedure 7), the report shows the current wave and the outlined waves in that ONE code block, one blank line between waves, with the captions of Step 7 (`Wave 2（見込み）1本`, …, `Wave 4（見込み）リリース（<X.Y.Z> の spec は 0 本）`), so one copy takes them all (developer 2026-10-24: 「３つを１つのコードとしてコピーしたいので、枠は１つで良い」). Put each outlined wave's 入る条件 as one line each right after the block, not inside it.
   `/kiro-wave` lands the inventory (PR → squash merge, after one approval dialog) and then starts the Opus specs of the current wave only as separate sessions, leaving the Fable ones to the developer; the outlined waves start after the next inventory confirms them. Say so in one line. For the release block it starts nothing: `/release` runs only when the developer types it — say so instead.
5. Decisions needed from the developer (none of them block the wave) and any manual steps — including "ゴール未設定" and any beyond-goal spec the roadmap or the developer wanted to run early (it needs the milestone scope changed first).
6. The overview page URL from Step 8, as one Markdown link whose text carries the inventory date and base SHA: `[ロードマップの俯瞰（棚卸 <date>・main <BASE>）](<url>)`. Never a bare URL or a code block (developer 2026-10-17: 「URLリンクにすればよい」).

Write this whole report as ordinary text **after** the `wrap_up` call, as the closing message, in full (text written before that call may reach the developer cut short). The approval box's question never replaces the report: the full report is always written in chat (areka developer 2026-10-16: 「ウェーブを教えてもらってないのに？」 — the wave was missing when only the approval box was shown).

## Step 11 — Approval gate (STOP here)
- After the report, STOP. Do not push, open a PR or merge.
- Only when the developer explicitly instructs it push the branch and open the PR with `gh pr create` (body ends with the required attribution line; avoid double backslashes in `gh` arguments). When the instruction includes the merge (e.g. 「PRしてマージ」「PRしてスクワッシュマージ」), run `gh pr merge --squash --delete-branch` right after without asking again, then report the PR number, title, changed-file summary and the main commit (areka developer 2026-11-14: 「毎回二度手間で困ってる」 — the second confirmation before the merge is removed). When it asks only for the PR (e.g. 「PRだけ」), stop after opening it and report the same summary. Do not wait for CI on a Markdown-only inventory. If the merge is refused, report it; do not route around the refusal with another tool.
- If the run was a dry run or the developer says not to merge the inventory, move the commit to a local backup branch (`git branch <name> <sha>`) instead of leaving it on the branch that will be merged.

</instructions>
