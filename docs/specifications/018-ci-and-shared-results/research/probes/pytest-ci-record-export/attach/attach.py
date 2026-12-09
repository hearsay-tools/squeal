"""Throwaway probe (topic pytest-ci-record-export, question 1).

Runs each CI-shaped pytest invocation twice in a fixture checkout: plain, and
with the attach `squeal ci record` would add (`PYTEST_ADDOPTS=-p squeal_pytest`
prepended, Squeal's runtime directory on `PYTHONPATH`, `SQUEAL_PYTEST_EVENTS`,
`SQUEAL_PYTEST_ROOT`). Compares stdout, stderr and exit code after removing
timings and temp paths, and counts the events the plugin wrote.

usage: python3 attach.py <fixture root> <runtime dir> <out dir> [scenario...]

ATTACH_MODE=addopts (default): the daemon's way, `-p squeal_pytest` in
PYTEST_ADDOPTS; <runtime dir> is the bundle's `dist/pytest`.
ATTACH_MODE=plugins: the probe runtime (`../ciruntime`, assembled by
`../setup-runtime.sh`), which asks for the plugin through PYTEST_PLUGINS from
its own `sitecustomize` and writes one events file per process.
"""

import json
import os
import re
import shutil
import subprocess
import sys
from collections import Counter

root, runtime, out = (os.path.abspath(p) for p in sys.argv[1:4])
os.makedirs(out, exist_ok=True)
venv_bin = os.path.join(root, ".venv", "bin")
py = os.path.join(venv_bin, "python")
base_env = {k: v for k, v in os.environ.items() if not k.startswith(("PYTEST", "SQUEAL", "VIRTUAL_ENV", "PYTHON"))}
uv = shutil.which("uv")
MODE = os.environ.get("ATTACH_MODE", "addopts")

SCENARIOS = [
    # name, argv, extra env
    ("bin-pytest", [f"{venv_bin}/pytest", "tests"], {}),
    ("python-m-pytest", [py, "-m", "pytest", "tests"], {}),
    ("path-pytest", ["pytest", "tests"], {"PATH": f"{venv_bin}:{os.environ['PATH']}", "VIRTUAL_ENV": f"{root}/.venv"}),
    ("uv-run-no-sync", [uv, "run", "--no-sync", "pytest", "tests"], {}),
    ("verbose-header", [py, "-m", "pytest", "-v", "tests"], {}),
    ("env-addopts-x", [py, "-m", "pytest", "tests"], {"PYTEST_ADDOPTS": "-x -p no:cacheprovider"}),
    ("autoload-off", [py, "-m", "pytest", "-p", "pytest_mock", "tests"], {"PYTEST_DISABLE_PLUGIN_AUTOLOAD": "1"}),
    ("block-squeal", [py, "-m", "pytest", "-p", "no:squeal_pytest", "tests"], {}),
    ("python-I", [py, "-I", "-m", "pytest", "tests"], {}),
    ("python-E", [py, "-E", "-m", "pytest", "tests"], {}),
    ("python-S", [py, "-S", "-m", "pytest", "tests"], {}),
    ("project-pythonpath", [py, "-m", "pytest", "tests"], {"PYTHONPATH": "src"}),
    ("cov", [py, "-m", "pytest", "--cov=app", "--cov-report=term", "tests"], {}),
    ("xdist-n2", [py, "-m", "pytest", "-n", "2", "-p", "no:randomly", "tests"], {}),
    ("project-plugins-env", [py, "-m", "pytest", "tests"], {"PYTEST_DISABLE_PLUGIN_AUTOLOAD": "1", "PYTEST_PLUGINS": "pytest_mock"}),
    ("xdist-loadfile", [py, "-m", "pytest", "-n", "2", "--dist", "loadfile", "tests"], {}),
    ("split-1-of-2", [py, "-m", "pytest", "--splits", "2", "--group", "1", "tests"], {}),
    ("shard-0-of-2", [py, "-m", "pytest", "--shard-id", "0", "--num-shards", "2", "tests"], {}),
    ("subset-k", [py, "-m", "pytest", "-k", "add", "tests"], {}),
    ("pytester-nested", [py, "-m", "pytest", "nested"], {}),
    ("outcomes", [py, "-m", "pytest", "outcomes/test_pass.py", "outcomes/test_fail.py", "outcomes/test_phases.py",
                  "outcomes/test_collection_error.py", "outcomes/test_module_skip.py", "outcomes/test_spawn_module.py"], {}),
]

TIMING = re.compile(r"\b\d+\.\d+s\b|\(\d+:\d\d:\d\d\)")
TMP = re.compile(r"/tmp/pytest-of-[^/\s]+/pytest-\d+")
GW = re.compile(r"\[gw\d\][^\n]*")


def norm(text):
    text = TIMING.sub("<t>", text)
    text = TMP.sub("<tmp>", text)
    # xdist prints per-worker progress in nondeterministic order
    return text


def run(argv, env):
    p = subprocess.run(argv, cwd=root, env=env, capture_output=True, text=True, timeout=600)
    return p.returncode, p.stdout, p.stderr


def clean():
    for d in ("__pycache__",):
        for dirpath, dirnames, _ in os.walk(root):
            if ".venv" in dirpath:
                continue
            for name in list(dirnames):
                if name == d:
                    shutil.rmtree(os.path.join(dirpath, name), ignore_errors=True)
    shutil.rmtree(os.path.join(root, ".pytest_cache"), ignore_errors=True)


rows = []
only = set(sys.argv[4:])
for name, argv, extra in SCENARIOS:
    if only and name not in only:
        continue
    env = {**base_env, **extra}
    clean()
    plain = run(argv, env)
    events = os.path.join(out, f"{name}.events.jsonl")
    if os.path.exists(events):
        os.remove(events)
    attached = dict(env)
    attached["PYTHONPATH"] = os.pathsep.join(x for x in (env.get("PYTHONPATH"), runtime) if x)
    attached["SQUEAL_PYTEST_ROOT"] = root
    files = []
    if MODE == "addopts":
        attached["PYTEST_ADDOPTS"] = " ".join(x for x in ("-p squeal_pytest", env.get("PYTEST_ADDOPTS", "")) if x)
        attached["SQUEAL_PYTEST_EVENTS"] = events
        files = [events]
    else:
        ci = os.path.join(out, f"{name}.ci")
        shutil.rmtree(ci, ignore_errors=True)
        attached["SQUEAL_PROBE_CI"] = ci
    clean()
    rec = run(argv, attached)
    if MODE != "addopts":
        evdir = os.path.join(out, f"{name}.ci", "events")
        files = [os.path.join(evdir, f) for f in sorted(os.listdir(evdir))] if os.path.isdir(evdir) else []
    counts = Counter()
    pids = set()
    for events in files:
        for line in open(events):
            try:
                ev = json.loads(line)
            except ValueError:
                counts["bad"] += 1
                continue
            counts[ev.get("type")] += 1
            if ev.get("type") == "start":
                pids.add(ev.get("pid"))
            if ev.get("type") == "ci":
                counts["ci:" + (ev.get("worker") or "main")] += 1
    same_out = norm(plain[1]) == norm(rec[1])
    same_err = norm(plain[2]) == norm(rec[2])
    if not (same_out and same_err):
        with open(os.path.join(out, f"{name}.diff.txt"), "w") as f:
            f.write("=== plain stdout\n" + plain[1] + "\n=== plain stderr\n" + plain[2])
            f.write("\n=== recorded stdout\n" + rec[1] + "\n=== recorded stderr\n" + rec[2])
    rows.append(
        {
            "scenario": name,
            "exit": [plain[0], rec[0]],
            "stdout_equal": same_out,
            "stderr_equal": same_err,
            "processes": len(pids),
            "events": dict(sorted(counts.items())),
        }
    )
    print(json.dumps(rows[-1]), flush=True)

with open(os.path.join(out, f"attach-{MODE}.json"), "w") as f:
    json.dump(rows, f, indent=1)
