"""How far each spec is on a git ref, so /kiro-wave and /kiro-next pick the right first command.

Usage (at the repository root):
  python -I .claude/skills/kiro-wave/scripts/spec-state.py <ref> <name>...
  python -I .claude/skills/kiro-wave/scripts/spec-state.py --self-test

Prints one "<state> <name>" line per spec:
  missing       no folder with a brief.md or spec.json
  new           brief.md only                               -> starts with /kiro-start
  started       spec.json exists, tasks not approved yet    -> its own session continues it
  ready         tasks approved, no task checked off         -> starts with /kiro-validate-design
  implementing  at least one task checked off               -> its own session continues it
  done          under completed/
"ready_for_implementation" is not used: finished specs carry both true and false there.
"""
import json
import re
import subprocess
import sys

SPECS = ".kiro/specs"
CHECKED = re.compile(r"^\s*- \[[xX]\]", re.M)


def state(has_brief, spec_json, tasks_md, completed):
    if completed:
        return "done"
    if spec_json is None:
        return "new" if has_brief else "missing"
    tasks = json.loads(spec_json).get("approvals", {}).get("tasks", {})
    if tasks.get("approved") is not True or tasks_md is None:
        return "started"
    return "implementing" if CHECKED.search(tasks_md) else "ready"


def show(ref, path):
    r = subprocess.run(["git", "show", f"{ref}:{path}"], capture_output=True)
    return r.stdout.decode("utf-8") if r.returncode == 0 else None


def spec_state(ref, name):
    d = f"{SPECS}/{name}"
    done = show(ref, f"{SPECS}/completed/{name}/spec.json") or show(ref, f"{SPECS}/completed/{name}/brief.md")
    return state(show(ref, f"{d}/brief.md") is not None, show(ref, f"{d}/spec.json"), show(ref, f"{d}/tasks.md"), bool(done))


def self_test():
    ok, no = '{"approvals":{"tasks":{"approved":true}}}', '{"approvals":{"tasks":{"approved":false}}}'
    assert state(False, None, None, False) == "missing"
    assert state(True, None, None, False) == "new"
    assert state(True, no, "- [ ] 1.", False) == "started"
    assert state(True, "{}", None, False) == "started"
    assert state(True, ok, None, False) == "started"
    assert state(True, ok, "- [ ] 1. a\n  - [ ] 1.1 `[x]` in the text\n", False) == "ready"
    assert state(True, ok, "- [ ] 1. a\n  - [x] 1.1 b\n", False) == "implementing"
    assert state(True, ok, "- [x] 1.", True) == "done"
    print("selftest: all passed")


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    if sys.argv[1:] == ["--self-test"]:
        self_test()
        return 0
    ref, names = sys.argv[1], sys.argv[2:]
    subprocess.run(["git", "rev-parse", "--verify", "--quiet", f"{ref}^{{commit}}"], check=True, stdout=subprocess.DEVNULL)
    for name in names:
        if not re.fullmatch(r"[A-Za-z0-9-]+", name):
            print(f"FAIL bad spec name: {name}", file=sys.stderr)
            return 1
        print(f"{spec_state(ref, name)} {name}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
