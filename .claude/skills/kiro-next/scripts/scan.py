"""Step 0-3 groundwork for /kiro-next: the facts an inventory needs, in a few lines.

Usage (run at the worktree root; the scratch directory must exist):
  python -I .claude/skills/kiro-next/scripts/scan.py --out <scratch> [--base <sha>]
  python -I .claude/skills/kiro-next/scripts/scan.py --self-test

Prints: the previous and current base, the specs that landed in between, branches that may be
in flight, the specs ready to implement (tasks approved, none checked off; measured by their
design.md, not their brief), the current goal (first version table whose tag vX.Y.Z is not on origin) and its
unfinished specs, the ledger-vs-folder check, counts, the roadmap headings with line ranges,
the specs to re-measure, the later-version fillers (younger version first) and the version-free
fillers, with the reason for each. Writes <out>/diff-files.md (files changed
since the previous inventory) and <out>/facts-<spec>.md for each picked spec and filler (the files its brief
names: tracked or not, lines, changed since the previous inventory).
Exit 1 when the roadmap has no previous inventory heading.
"""
import importlib.util
import os
import re
import subprocess
import sys

ROADMAP = ".kiro/steering/roadmap.md"
SPECS = ".kiro/specs"
INVENTORY = re.compile(r"^## 棚卸（(\d{4}-\d{2}-\d{2})・main `([0-9a-f]{7,40})`")
VERSION = re.compile(r"\d+\.\d+\.\d+")
SPEC_NAME = re.compile(r"^[a-z0-9]+(-[a-z0-9]+)+$")
REMEASURE = "棚卸の再測定"
# Backticked tokens that look like a path: a slash, or a file extension
PATH_TOKEN = re.compile(r"`([^`\s]*(?:/|\.(?:rs|lua|md|toml|yml|yaml|ps1|mjs|js|json|pest|bat|py|lock))[^`\s]*)`")


def git(*args):
    r = subprocess.run(["git", *args], capture_output=True, text=True, encoding="utf-8")
    if r.returncode != 0:
        raise RuntimeError(f"git {' '.join(args)}: {r.stderr.strip()}")
    return r.stdout


def spec_states(ref, dirs):
    """{folder: state} by the kiro-wave skill's spec-state.py, the one place that decides it."""
    path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "kiro-wave", "scripts", "spec-state.py")
    if not os.path.exists(path):
        return {}
    sys.dont_write_bytecode = True  # `git add -A` would pick up a __pycache__
    spec = importlib.util.spec_from_file_location("spec_state", path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return {d: mod.spec_state(ref, d) for d in dirs}


def spec_name(cell):
    """Leading spec-like name of a table cell or ledger head, or None."""
    m = re.match(r"`?([a-z0-9-]+)", cell.strip())
    return m.group(1) if m and SPEC_NAME.match(m.group(1)) else None


def prev_inventory(lines):
    for l in lines:
        m = INVENTORY.match(l)
        if m:
            return m.group(1), m.group(2)
    return None


def headings(lines):
    """(start, end, text) for every ## and ### heading; end is the last line of its section (1-based)."""
    idx = [(i, l) for i, l in enumerate(lines) if l.startswith("## ") or l.startswith("### ")]
    out = []
    for k, (i, l) in enumerate(idx):
        level = l.split(" ")[0]
        end = next((j for j, m in idx[k + 1:] if len(m.split(" ")[0]) <= len(level)), len(lines))
        out.append((i + 1, end, l))
    return out


def version_tables(lines):
    """[(version, [spec names])] for each table whose header starts | 順 | spec |, under a ## heading naming a version."""
    out, heading, i = [], "", 0
    while i < len(lines):
        l = lines[i]
        if l.startswith("## "):
            heading = l
        if l.startswith("|") and [c.strip() for c in l.strip().strip("|").split("|")][:2] == ["順", "spec"]:
            names, i = [], i + 2
            while i < len(lines) and lines[i].startswith("|"):
                cells = [c.strip() for c in lines[i].strip().strip("|").split("|")]
                n = spec_name(cells[1]) if len(cells) > 1 else None
                if n:
                    names.append(n)
                i += 1
            v = VERSION.search(heading)
            if v:
                out.append((v.group(0), names))
            continue
        i += 1
    return out


def later_specs(tables, goal_version, unfinished):
    """[(version, spec)] of the unfinished specs in the version tables after the current goal, by
    version number: the fillers a spare seat takes first, younger version first."""
    num = lambda v: tuple(map(int, v.split(".")))
    seen, out = {n for v, names in tables if v == goal_version for n in names}, []
    for v, names in sorted(tables, key=lambda x: num(x[0])):
        for n in names if num(v) > num(goal_version) else []:
            if n in unfinished and n not in seen:
                seen.add(n)
                out.append((v, n))
    return out


def ledger(lines):
    """{name: (done, deps)} from the - [ ] / - [x] rows of ## Specs (dependency order)."""
    rows, inside = {}, False
    for l in lines:
        if l.startswith("## "):
            inside = l.startswith("## Specs (dependency order)")
            continue
        m = re.match(r"^- \[( |x)\] ([a-z0-9-]+) -- (.*)$", l) if inside else None
        if m:
            d = m.group(3).rfind("Dependencies:")
            deps = re.findall(r"[a-z0-9]+(?:-[a-z0-9]+)+", m.group(3)[d:]) if d >= 0 else []
            rows.setdefault(m.group(2), (m.group(1) == "x", deps))
    return rows


def free_specs(lines):
    """Spec names of the 版に縛らない paragraph (the fillers) under ## 版がまだ決まっていないもの.
    The bullets of that section wait for areka and are not fillers."""
    out, inside = [], False
    for l in lines:
        if l.startswith("## "):
            inside = l.startswith("## 版がまだ決まっていないもの")
        elif inside and l.startswith("版に縛らない"):
            out += [t for t in re.findall(r"`([^`]+)`", l) if SPEC_NAME.match(t)]
    return out


def residents(lines):
    out, inside = [], False
    for l in lines:
        if l.startswith("#"):
            inside = l.startswith("### 常駐 spec")
            continue
        m = re.match(r"^- `([a-z0-9-]+)`", l) if inside else None
        if m:
            out.append(m.group(1))
    return out


def latest_remeasure(text):
    """The newest 棚卸の再測定 section of a brief (the last one), else the whole brief."""
    parts = re.split(r"(?m)^(?=## )", text.replace("\r\n", "\n"))
    hits = [p for p in parts if REMEASURE in p.split("\n", 1)[0]]
    return hits[-1] if hits else text


def path_tokens(text):
    seen = []
    for t in PATH_TOKEN.findall(text):
        t = t.removeprefix("./").rstrip("、。,")
        # a slash command, or a bare top-level folder (`tools/`), names nothing worth matching
        if t and t not in seen and not t.startswith(("http", "/")) and not re.fullmatch(r"[^/]+/", t):
            seen.append(t)
    return seen


# Changed files that never make a spec worth re-measuring: steering, specs and the workflow skills
# (allowed overlaps), and generated skill references
QUIET = re.compile(r"^(\.kiro/|\.claude/skills/kiro-|\.claude/skills/[^/]+/references/)")


def touches(token, path):
    """Does a brief's path token name this repository path (suffix match, or a folder prefix)?"""
    if token.endswith("/"):
        return f"/{token}" in f"/{path}"
    return path == token or path.endswith("/" + token)


def pick(goal_specs, candidates, briefs, diff, landed, rows):
    """[(spec, reason)] to re-measure: every unfinished goal spec, then the other candidates (the
    fillers) whose latest measurement names a changed file, or whose functional
    predecessor landed."""
    out = [(s, "goal") for s in goal_specs]
    diff = [p for p in diff if not QUIET.match(p)]
    for s in sorted(candidates):
        if s in goal_specs:
            continue
        hit = next((p for t in path_tokens(latest_remeasure(briefs.get(s, ""))) for p in diff if touches(t, p)), None)
        dep = next((d for d in rows.get(s, (False, []))[1] if d in landed), None)
        if hit:
            out.append((s, f"diff: {hit}"))
        elif dep:
            out.append((s, f"dep landed: {dep}"))
    return out


def facts(tokens, tracked, diff):
    """One line per token: the tracked files it names, their lines, and whether they changed."""
    lines, seen = [], set()
    for t in tokens[:40]:
        files = [p for p in tracked if touches(t, p) and p not in seen and (t.startswith(".kiro") or not p.startswith(".kiro/"))]
        seen.update(files)
        if not files and any(touches(t, p) for p in tracked):
            continue
        if not files:
            lines.append(f"- `{t}`: not tracked (new file, or a stale name)")
        elif len(files) > 3:
            ch = sum(1 for p in files if p in diff)
            lines.append(f"- `{t}`: {len(files)} files, {ch} changed")
        else:
            for p in files:
                try:
                    n = sum(1 for _ in open(p, encoding="utf-8", errors="replace"))
                except OSError:
                    n = "?"
                lines.append(f"- `{p}`: {n} lines{', changed' if p in diff else ''}")
    return lines


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    if "--self-test" in sys.argv:
        return self_test()
    out = sys.argv[sys.argv.index("--out") + 1]
    base = sys.argv[sys.argv.index("--base") + 1] if "--base" in sys.argv else git("rev-parse", "HEAD").strip()
    lines = open(ROADMAP, encoding="utf-8").read().splitlines()
    prev = prev_inventory(lines)
    if prev is None:
        print("FAIL no previous inventory heading (## 棚卸（…・main `…`）)", file=sys.stderr)
        return 1
    date, prev_sha = prev
    landed = sorted({p.split("/")[3] for p in git("diff", "--name-only", "--diff-filter=A", prev_sha, base, "--", f"{SPECS}/completed/").split()})
    diff = git("diff", "--name-only", prev_sha, base).split()
    tracked = git("ls-files").split()
    folders = sorted(d for d in os.listdir(SPECS) if d != "completed" and os.path.isdir(f"{SPECS}/{d}"))
    res = residents(lines)
    unfinished = set(folders) - set(res)
    rows = ledger(lines)
    briefs = {s: open(f"{SPECS}/{s}/brief.md", encoding="utf-8").read() for s in unfinished if os.path.exists(f"{SPECS}/{s}/brief.md")}

    ready = {d for d, st in spec_states(base, [s for s in unfinished if os.path.exists(f"{SPECS}/{s}/spec.json")]).items() if st == "ready"}
    texts = briefs | {s: open(f"{SPECS}/{s}/design.md", encoding="utf-8").read() for s in ready if os.path.exists(f"{SPECS}/{s}/design.md")}

    tags = set(re.findall(r"refs/tags/(v\d+\.\d+\.\d+)$", git("ls-remote", "--tags", "origin", "refs/tags/v*"), re.M))
    tables = version_tables(lines)
    goal = next(((v, names) for v, names in tables if f"v{v}" not in tags), None)
    goal_specs = [n for n in goal[1] if n in unfinished] if goal else sorted(unfinished)

    me = git("rev-parse", "--abbrev-ref", "HEAD").strip()
    branches = [b.strip() for b in git("branch", "-r", "--format=%(refname:short)").split() if b.startswith("origin/claude/")]
    branches += [l.split("refs/heads/")[1] for l in git("worktree", "list", "--porcelain").splitlines() if l.startswith("branch refs/heads/")]
    merged = set(git("branch", "-r", "--merged", base, "--format=%(refname:short)").split())
    inflight = sorted({(s, b) for b in branches if me not in b and b not in merged for s in unfinished if s in b and not (s in ready and b.endswith(f"kiro-start-{s}"))})

    print(f"prev {date} {prev_sha} -> base {base[:8]}")
    print(f"landed ({len(landed)}): {', '.join(landed) or 'none'}")
    print(f"diff: {len(diff)} files -> {out}/diff-files.md")
    print("in flight? " + ("; ".join(f"{s} ({b})" for s, b in inflight) or "none") + "  (name match only: check each)")
    print(f"ready to implement ({len(ready)}; start with /kiro-validate-design): {', '.join(sorted(ready)) or 'none'}")
    print(f"goal: {goal[0] + ' (no tag)' if goal else 'none (ゴール未設定)'}; unfinished in goal: {', '.join(goal_specs) or 'none'}")
    open_rows = {n for n, (d, _) in rows.items() if not d}
    done_rows = sorted(n for n, (d, _) in rows.items() if d)
    print(f"ledger: {len(open_rows)} open rows / {len(unfinished)} folders"
          f"; rows without folder: {', '.join(sorted(open_rows - unfinished)) or 'none'}"
          f"; folders without row: {', '.join(sorted(unfinished - open_rows)) or 'none'}"
          f"; [x] rows to fold: {', '.join(done_rows) or 'none'}")
    print(f"counts: completed {len(os.listdir(SPECS + '/completed'))}, briefs {len(unfinished)}, resident {', '.join(res) or 'none'}")
    print("roadmap headings (line ranges):")
    for s, e, h in headings(lines):
        print(f"  L{s}-{e} {h[:80]}")
    later = later_specs(tables, goal[0], unfinished) if goal else []
    free = [s for s in free_specs(lines) if s in unfinished and s not in goal_specs and s not in {n for _, n in later}]
    fillers = [n for _, n in later] + free
    moved = dict(pick([], set(fillers), texts, diff, set(landed), rows))
    picks = pick(goal_specs, set(), texts, diff, set(landed), rows)
    print(f"re-measure ({len(picks)}):")
    for s, why in picks:
        print(f"  {s} -- {why}")
    print(f"later-version fillers, younger version first ({len(later)}; re-measure only those a spare seat may take):")
    for v, s in later:
        print(f"  {v} {s} -- {moved.get(s, 'unchanged since its last measurement')}")
    print(f"version-free fillers ({len(free)}; re-measure only those a spare seat may take):")
    for s in free:
        print(f"  {s} -- {moved.get(s, 'unchanged since its last measurement')}")
    for s in [s for s, _ in picks] + fillers:
        sheet = facts(path_tokens(latest_remeasure(texts.get(s, ""))), tracked, set(diff))
        with open(f"{out}/facts-{s}.md", "w", encoding="utf-8") as f:
            f.write(f"# {s} -- files its latest measurement names (base {base[:8]}, changed = since {prev_sha})\n" + "\n".join(sheet) + "\n")
    with open(f"{out}/diff-files.md", "w", encoding="utf-8") as f:
        f.write("\n".join(diff) + "\n")
    return 0


SAMPLE = """# Roadmap
### 常駐 spec（再実行型）
- `loop-spec` — 常駐
## 0.2.0 の範囲
| 順 | spec | 要件定義 |
| -- | ---- | -------- |
| 0 | done-one | Opus |
| 1 | `next-one`（注） | Opus |
| 2 | 0.2.0 のリリース | — |
## 棚卸（2026-01-02・main `abc1234`）
### ウェーブ（2026-01-02）
## 版がまだ決まっていないもの
- `wait-one`: 着地待ち
版に縛らない割り込みの候補は `free-one`（`a/b`）の 1 本。
## Specs (dependency order)
- [x] done-one -- 終わった。Dependencies: none
- [ ] next-one -- 次。Dependencies: done-one
- [ ] far-one -- 遠い。Dependencies: next-one（注の other-x）
"""

BRIEF = """# Brief: far-one
古い `crates/a/old.rs`
## 2026-01-01 棚卸の再測定（main `aaa`）
- 触るファイル: `crates/a/old.rs`
## 2026-01-02 棚卸の再測定（main `bbb`）
- 触るファイル: `crates/b/new.rs`、`book/src/x/`、`tools/`、`/kiro-next`、https://example.com/a.md は無視
"""


def self_test():
    lines = SAMPLE.splitlines()
    assert prev_inventory(lines) == ("2026-01-02", "abc1234")
    assert version_tables(lines) == [("0.2.0", ["done-one", "next-one"])], version_tables(lines)
    rows = ledger(lines)
    assert rows["next-one"] == (False, ["done-one"]) and rows["done-one"][0], rows
    assert rows["far-one"][1] == ["next-one", "other-x"], rows
    assert residents(lines) == ["loop-spec"]
    tables = [("0.10.0", ["c-c"]), ("0.2.0", ["a-a"]), ("0.3.0", ["b-b", "a-a", "done-one"]), ("0.1.0", ["old-one"])]
    assert later_specs(tables, "0.2.0", {"a-a", "b-b", "c-c", "old-one"}) == [("0.3.0", "b-b"), ("0.10.0", "c-c")]
    assert free_specs(lines) == ["free-one"], free_specs(lines)
    h = headings(lines)
    assert h[0][2].startswith("### 常駐") and any(x[2].startswith("## 棚卸") and x[1] == 11 for x in h), h
    sec = latest_remeasure(BRIEF)
    assert "new.rs" in sec and "old.rs" not in sec
    assert path_tokens(sec) == ["crates/b/new.rs", "book/src/x/"], path_tokens(sec)
    assert touches("b/new.rs", "crates/b/new.rs") and not touches("new.rs", "crates/b/renew.rs")
    assert touches("book/src/x/", "book/src/x/y.md") and not touches("src/x/", "book/src/xx/y.md")
    unfinished = {"next-one", "far-one", "idle-one"}
    briefs = {"far-one": BRIEF, "idle-one": "`crates/a/old.rs`"}
    got = pick(["next-one"], unfinished, briefs, ["crates/b/new.rs"], set(), rows)
    assert got == [("next-one", "goal"), ("far-one", "diff: crates/b/new.rs")], got
    assert pick([], unfinished, briefs, [".kiro/steering/x/a.md", ".claude/skills/kiro-next/old.rs"], set(), rows) == []
    got = pick([], unfinished, {}, [], {"next-one"}, rows)
    assert got == [("far-one", "dep landed: next-one")], got
    assert facts(["zz/none.rs"], ["crates/a.rs"], set()) == ["- `zz/none.rs`: not tracked (new file, or a stale name)"]
    assert facts(["a.rs", "crates/a.rs", "tech.md"], ["crates/a.rs", ".kiro/x/tech.md"], set()) == ["- `crates/a.rs`: ? lines"], facts(["a.rs", "crates/a.rs", "tech.md"], ["crates/a.rs", ".kiro/x/tech.md"], set())
    print("selftest: all passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
