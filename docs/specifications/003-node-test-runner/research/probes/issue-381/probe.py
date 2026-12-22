#!/usr/bin/env python3
"""Throwaway minimal-repository probe. Uses the installed Squeal CLI, no packages."""
import json
import os
import pathlib
import shutil
import subprocess
import tempfile

cli = pathlib.Path(os.environ.get("SQUEAL_CLI", "~/.codex/plugins/data/squeal-hearsay/versions/0.1.812/dist/cli/squeal.mjs")).expanduser()
load = os.getloadavg()[0]
cpus = os.cpu_count()
print(f"load1={load}; CPUs={cpus}", flush=True)
if load > cpus:
    raise SystemExit("not reproduced, because load1 exceeds CPU count")
root = pathlib.Path(tempfile.mkdtemp(prefix="squeal-issue-381-"))
print(f"probe repository: {root}", flush=True)

def run(args, timeout=40):
    print("$ " + " ".join(map(str, args)), flush=True)
    try:
        result = subprocess.run(list(map(str, args)), cwd=root, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=timeout)
        print(result.stdout, end="", flush=True)
        print(f"[exit {result.returncode}]", flush=True)
    except subprocess.TimeoutExpired as error:
        print((error.stdout or b"").decode() if isinstance(error.stdout, bytes) else error.stdout, flush=True)
        print(f"[timeout {timeout}s]", flush=True)

def squeal(*args):
    run(["node", "--disable-warning=ExperimentalWarning", cli, *args])

try:
    run(["git", "init", "-q"])
    (root / "package.json").write_text(json.dumps({"name": "issue-381-probe", "private": True, "type": "module", "scripts": {"test": "node --test test/*.test.mjs"}}) + "\n")
    (root / "squeal.config.json").write_text(json.dumps({"nodeTest": [{"name": "unit", "include": ["test/*.test.mjs"]}], "remote": {"allowed": False}}) + "\n")
    (root / "vite.config.ts").write_text("export default {};\n")
    (root / "test").mkdir()
    (root / "test" / "example.test.mjs").write_text("import test from 'node:test';\nimport assert from 'node:assert/strict';\ntest('adds', () => assert.equal(1 + 1, 2));\n")
    run(["git", "add", "."])
    run(["git", "-c", "user.name=Probe", "-c", "user.email=probe@example.invalid", "commit", "-qm", "fixture"])
    run(["node", "--version"])
    squeal("--version")
    print("=== root vite.config.ts present; no dependencies ===", flush=True)
    squeal("checks")
    squeal("setup", "--check", "--json")
    squeal("warmup")
    squeal("status", "--full")
    squeal("status", "--wait", "3000", "test/example.test.mjs", "--json")
    squeal("checks")
    squeal("stop", "--until-start")
    (root / "vite.config.ts").unlink()
    run(["git", "add", "-u"])
    run(["git", "-c", "user.name=Probe", "-c", "user.email=probe@example.invalid", "commit", "-qm", "remove Vite config"])
    print("=== same repository with vite.config.ts removed ===", flush=True)
    squeal("start")
    squeal("warmup")
    squeal("status", "--wait", "3000", "test/example.test.mjs", "--json")
    squeal("checks")
finally:
    squeal("stop", "--until-start")
    shutil.rmtree(root)
