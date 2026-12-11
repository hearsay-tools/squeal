"""Throwaway Git-only replay of issue 372; runs no tests and installs nothing."""
import json
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
SOURCE = Path.home() / "projects/cezar"
CLI = Path.home() / ".codex/plugins/data/squeal-hearsay/bin/squeal"
BASE = "ff9fe58ad573a529e348ce4994ce26e10bbf118e"
REF = "refs/squeal/" + BASE
FIXTURE = HERE / "fixture"


def run(args, cwd=SOURCE, data=None):
    return subprocess.run(args, cwd=cwd, input=data, capture_output=True,
                          check=True, timeout=90).stdout


def git(*args, cwd=SOURCE, data=None):
    return run(["git", *args], cwd, data)


FIXTURE.mkdir(exist_ok=True)
git("init", "-q", cwd=FIXTURE)
objects = git("rev-parse", "--git-path", "objects").decode().strip()
objects = (SOURCE / objects).resolve()
(FIXTURE / ".git/objects/info/alternates").write_text(str(objects) + "\n")
git("update-ref", "refs/heads/base", BASE, cwd=FIXTURE)
git("symbolic-ref", "HEAD", "refs/heads/base", cwd=FIXTURE)
git("update-ref", REF, git("rev-parse", REF).decode().strip(), cwd=FIXTURE)
for key, value in [("user.name", "Throwaway research probe"),
                   ("user.email", "probe@example.invalid")]:
    git("config", key, value, cwd=FIXTURE)
pin = git("show", BASE + ":.node-version").decode().strip()
summary = {"base": BASE, "exportRef": REF, "node": pin, "cases": []}
for index, path in enumerate([
    "packages/web/src/routes/new-task.tsx",
    "packages/web/src/routes/task-thread/task-menu.tsx",
]):
    git("read-tree", BASE, cwd=FIXTURE)
    original = git("show", BASE + ":" + path)
    blob = git("hash-object", "-w", "--stdin", cwd=FIXTURE,
               data=original + b"\n// issue-372 selection probe\n").decode().strip()
    git("update-index", "--cacheinfo", "100644," + blob + "," + path, cwd=FIXTURE)
    tree = git("write-tree", cwd=FIXTURE).decode().strip()
    commit = git("commit-tree", tree, "-p", BASE, cwd=FIXTURE,
                 data=b"Throwaway issue-372 probe\n").decode().strip()
    args = [str(CLI), "ci", "select", "--base", BASE, "--to", commit,
            "--target-node", pin, "--target-platform", "linux",
            "--target-arch", "x64", "--format", "json"]
    result = subprocess.run(args, cwd=FIXTURE, capture_output=True, timeout=90)
    if result.returncode:
        raise RuntimeError(result.stderr.decode())
    plan = json.loads(result.stdout)
    (HERE / f"selection-{index}.json").write_bytes(result.stdout)
    e2e = next(p for p in plan["projects"] if p["project"] == "e2e")
    summary["cases"].append({"path": path, "commit": commit,
        "project": e2e, "full": plan["full"], "reasons": plan["reasons"],
        "stderr": result.stderr.decode()})
(HERE / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
for case in summary["cases"]:
    e2e = case["project"]
    print(json.dumps({"path": case["path"], "selected": len(e2e["selected"]),
                      "kept": e2e["keptCount"], "full": case["full"],
                      "sample": e2e["selected"][:1]}))
