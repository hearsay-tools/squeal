#!/usr/bin/env python3
"""Throwaway, read-only manifest probe for issue 320. No install or build."""
import json
import subprocess
from pathlib import Path

root = Path(__file__).resolve().parents[6]
revision = subprocess.check_output(["git", "rev-parse", "origin/main"], cwd=root, text=True).strip()
manifest = json.loads(subprocess.check_output(["git", "show", f"{revision}:package.json"], cwd=root, text=True))
print("revision:", revision, "version:", manifest["version"], flush=True)
print("load:", Path("/proc/loadavg").read_text().strip(), flush=True)
print("cpus:", subprocess.check_output(["getconf", "_NPROCESSORS_ONLN"], text=True).strip(), flush=True)
for name in ("check:bundles", "verify:candidate", "preinstall"):
    print(name, "present:", name in manifest["scripts"], flush=True)
for name in ("check:bundles", "verify:candidate"):
    command = ["pnpm", "run", name]
    print("command:", " ".join(command), flush=True)
    result = subprocess.run(command, cwd=root, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=20)
    print(result.stdout, end="", flush=True)
    print("exit:", result.returncode, flush=True)
