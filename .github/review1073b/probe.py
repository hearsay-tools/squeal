#!/usr/bin/env python3
"""Independent row 032-1073 probe.

Every assertion is made from the fixture's post-run witness and status output.
The probe uses a real sshd and a second Unix user on the runner.  Base is run
before head so the original refusal is visible before the repair is exercised.
"""
from __future__ import annotations

import argparse
import json
import os
import pathlib
import pwd
import shutil
import socket
import subprocess
import tempfile
import time
from typing import Any

ROOT = pathlib.Path.cwd()
ARTIFACTS = ROOT / "artifacts"
EVIDENCE = ROOT / "evidence"
EVIDENCE.mkdir(exist_ok=True)
BASE_SHA = "a72e0f0771afba3aafb3c5afb9d6a58ba78fcad0"
HEAD_SHA = "5b2c63ae8340fe2d37c639b9f649d5fdd98fb6b1"
STABLE_SHA = "ace84ed8f3eb094a23aca0bf28fb20aa36366dfe"


def run(argv: list[str], cwd: pathlib.Path, env: dict[str, str], timeout: int = 180) -> dict[str, Any]:
    started = time.monotonic()
    proc = subprocess.run(argv, cwd=cwd, env=env, text=True, capture_output=True, timeout=timeout)
    return {
        "argv": argv,
        "code": proc.returncode,
        "stdout": proc.stdout,
        "stderr": proc.stderr,
        "seconds": time.monotonic() - started,
    }


def sshd(root: pathlib.Path) -> tuple[subprocess.Popen[bytes], list[str], str]:
    user = "guest"
    subprocess.run(["sudo", "-n", "useradd", "-m", "-s", "/bin/bash", user], capture_output=True)
    host_key = root / "host-key"
    client_key = root / "client-key"
    run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", str(host_key)], root, os.environ.copy())
    run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", str(client_key)], root, os.environ.copy())
    auth = pathlib.Path("/home/guest/.ssh")
    subprocess.run(["sudo", "-n", "mkdir", "-p", str(auth)], check=True)
    subprocess.run(["sudo", "-n", "cp", str(client_key) + ".pub", str(auth / "authorized_keys")], check=True)
    subprocess.run(["sudo", "-n", "chown", "-R", "guest:guest", str(auth)], check=True)
    sock = socket.socket()
    sock.bind(("127.0.0.1", 0))
    port = sock.getsockname()[1]
    sock.close()
    config = root / "sshd_config"
    config.write_text(
        f"Port {port}\nListenAddress 127.0.0.1\nHostKey {host_key}\n"
        f"PidFile {root / 'sshd.pid'}\nAuthorizedKeysFile {auth / 'authorized_keys'}\n"
        "StrictModes no\nPasswordAuthentication no\nKbdInteractiveAuthentication no\n"
        "UsePAM yes\nAllowUsers guest\nLogLevel VERBOSE\n"
    )
    log = (root / "sshd.log").open("w")
    server = subprocess.Popen(["sudo", "-n", "/usr/sbin/sshd", "-D", "-e", "-f", str(config)], stdout=log, stderr=log)
    args = [
        "-p", str(port), "-i", str(client_key), "-o", "IdentitiesOnly=yes",
        "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=/dev/null", "-o", "BatchMode=yes",
    ]
    target = f"{user}@127.0.0.1"
    deadline = time.monotonic() + 10
    while time.monotonic() < deadline and not (root / "sshd.pid").exists():
        time.sleep(0.05)
    check = run(["ssh", *args, target, "printf '%s@%s' \"$USER\" \"$(hostname)\""], root, os.environ.copy(), 10)
    if check["code"] != 0:
        raise RuntimeError(check)
    return server, args, target


def side_command(side: str, env: dict[str, str]) -> list[str]:
    if side == "stable":
        return [env["NODE"], str(ARTIFACTS / side / "dist/cli/index.js")]
    return [str(ARTIFACTS / side / "squeal")]


def status_rows(payload: dict[str, Any]) -> list[dict[str, Any]]:
    selection = payload.get("selection")
    if not isinstance(selection, dict):
        return []
    rows = selection.get("testFiles")
    return rows if isinstance(rows, list) else []


def remote_witness(ssh_args: list[str], target: str, root: pathlib.Path, env: dict[str, str]) -> list[dict[str, Any]]:
    cmd = "find /home/guest -type f -name remote-proof.jsonl -print -exec cat {} \\;"
    found = run(["ssh", *ssh_args, target, cmd], root, env, 30)
    if found["code"] != 0:
        raise RuntimeError(found)
    rows: list[dict[str, Any]] = []
    for line in found["stdout"].splitlines():
        try:
            value = json.loads(line)
        except json.JSONDecodeError:
            continue
        if isinstance(value, dict) and "user" in value:
            rows.append(value)
    return rows


def base_files(root: pathlib.Path) -> int:
    result = subprocess.run(["git", "ls-files", "-z"], cwd=root, check=True, capture_output=True)
    return sum(1 for path in result.stdout.split(b"\0") if path.endswith(b".test.mjs") or path.endswith(b".test.cjs"))


def common_files(root: pathlib.Path) -> None:
    (root / ".gitignore").write_text("node_modules\nremote-proof.jsonl\n")
    (root / "package.json").write_text('{"name":"review-1073b","private":true,"type":"module"}\n')
    (root / "vitest.config.mjs").write_text("export default {test:{include:['*.test.mjs']}}\n")
    (root / "lib").mkdir()
    (root / "lib/load.mjs").write_text(
        "import {resolve} from 'node:path';import {pathToFileURL} from 'node:url';"
        "export const load=p=>import(pathToFileURL(resolve(process.cwd(),p)).href).then(m=>m.default,()=>0);\n"
    )


def witness_js(kind: str) -> str:
    return (
        "import {appendFileSync} from 'node:fs';import {hostname,userInfo} from 'node:os';"
        "import {execFileSync} from 'node:child_process';"
        f"const proof={json.dumps(kind)};"
        "const files=execFileSync('git',['ls-files','-z']).toString().split('\\0').filter(Boolean);"
        "appendFileSync('remote-proof.jsonl',JSON.stringify({kind:proof,user:userInfo().username,host:hostname(),"
        "pid:process.pid,testFiles:files.filter(x=>x.endsWith('.test.mjs')||x.endsWith('.test.cjs')).length,"
        "at:Date.now()})+'\\n');\n"
    )


def setup_vitest(root: pathlib.Path, version: str, source: str) -> None:
    package = json.loads((root / "package.json").read_text())
    package["devDependencies"] = {"vitest": version}
    (root / "package.json").write_text(json.dumps(package) + "\n")
    (root / "a.test.mjs").write_text(source)
    (root / "b.test.mjs").write_text(
        "import {test,expect} from 'vitest';import {load} from './lib/load.mjs';"
        "test('loader is shared',async()=>expect(typeof load).toBe('function'));\n"
    )


def start_daemon(root: pathlib.Path, side: str, env: dict[str, str], target: str, ssh_args: list[str]) -> list[dict[str, Any]]:
    cfg = pathlib.Path(env["HOME"]) / ".config/squeal"
    cfg.mkdir(parents=True)
    settings = {
        "repositories": {
            str(root): {
                "provider": "ssh",
                "providerConfig": {"target": target, "args": ssh_args, "node": "node", "cache": ".squeal-remote"},
                "planning": "remote", "lanes": "all", "runners": "all", "whenLost": "not-run",
                "environmentMode": "remote-key", "start": "on-demand", "diskCheck": {"enabled": False},
            }
        }
    }
    (cfg / "pools.json").write_text(json.dumps(settings))
    env["SQUEAL_RUNNER_HOST"] = str(ARTIFACTS / side / "host/cli/squeal.mjs")
    launch = side_command(side, env)
    return [run([*launch, "start"], root, env, 120)]


def run_vitest(side: str, version: str, round_no: int) -> dict[str, Any]:
    temp = pathlib.Path(tempfile.mkdtemp(prefix="review-1073b-a-"))
    repo = temp / "repo"
    home = temp / "home"
    repo.mkdir(mode=0o755)
    home.mkdir(mode=0o755)
    env = dict(os.environ, HOME=str(home), XDG_CONFIG_HOME=str(home / ".config"), XDG_STATE_HOME=str(home / ".state"), XDG_CACHE_HOME=str(home / ".cache"), XDG_RUNTIME_DIR=str(home), NODE=os.environ.get("NODE", "node"), GIT_NO_REPLACE_OBJECTS="1")
    server = None
    launch: list[str] | None = None
    try:
        server, ssh_args, target = sshd(temp)
        common_files(repo)
        reset = "vi.resetModules();" if version.startswith("4.") else ""
        source = (
            "import {test,expect,vi} from 'vitest';import {load} from './lib/load.mjs';"
            "import {mkdtempSync,writeFileSync,rmSync} from 'node:fs';import {tmpdir} from 'node:os';"
            "import {join} from 'node:path';import {pathToFileURL} from 'node:url';"
            f"{witness_js('A')}test('temporary import',async()=>{{{reset}const d=mkdtempSync(join(tmpdir(),'review-1073b-'+crypto.randomUUID()+'-'));"
            "const file=join(d,'m-'+crypto.randomUUID()+'.mjs');writeFileSync(file,'export default 1');"
            "try{expect(await load(pathToFileURL(file).href)).toBe(1)}finally{rmSync(d,{recursive:true,force:true})}}});\n"
        )
        setup_vitest(repo, version, source)
        subprocess.run(["git", "init", "-q"], cwd=repo, check=True)
        subprocess.run(["git", "add", "."], cwd=repo, check=True)
        install = run(["pnpm", "install", "--ignore-scripts", "--no-frozen-lockfile"], repo, env, 180)
        if install["code"] != 0:
            raise RuntimeError(install)
        calls = start_daemon(repo, side, env, target, ssh_args)
        launch = side_command(side, env)
        waits = []
        rows: list[dict[str, Any]] = []
        for n in range(3):
            waited = run([*launch, "status", "--wait", "60000", "--json", "a.test.mjs", "b.test.mjs"], repo, env, 90)
            calls.append(waited)
            waits.append(waited)
            try:
                payload = json.loads(waited["stdout"])
            except json.JSONDecodeError:
                payload = {}
            rows.extend(status_rows(payload))
            if n < 2:
                for name in ("a.test.mjs", "b.test.mjs"):
                    with (repo / name).open("a") as output:
                        output.write(f"// round {round_no}-{n}-{time.time_ns()}\n")
        final = run([*launch, "status", "--json", "a.test.mjs", "b.test.mjs"], repo, env, 90)
        calls.append(final)
        plain = run(["pnpm", "exec", "vitest", "run", "--reporter=json"], repo, env, 120)
        calls.append(plain)
        witness = remote_witness(ssh_args, target, repo, env)
        if not witness or any(row["user"] != "guest" for row in witness):
            raise AssertionError({"remoteWitness": witness})
        payload = json.loads(final["stdout"])
        final_rows = status_rows(payload)
        verdicts = {row.get("path"): {"state": row.get("state"), "verdict": row.get("verdict")} for row in final_rows}
        accepted = all(item.get("state") == "current" and item.get("verdict") == "pass" for item in verdicts.values())
        return {"side": side, "version": version, "round": round_no, "sourceSha": (ARTIFACTS / side / "source-sha.txt").read_text().strip(), "testFiles": base_files(repo), "waitRows": rows, "final": verdicts, "accepted": accepted, "plainExit": plain["code"], "plainSeconds": plain["seconds"], "remoteWitness": witness, "calls": calls}
    finally:
        if launch is not None:
            run([*launch, "stop"], repo, env, 30)
        if server is not None:
            server.terminate()
            try:
                server.wait(5)
            except subprocess.TimeoutExpired:
                server.kill()
        shutil.rmtree(temp, ignore_errors=True)


def run_b(side: str, round_no: int) -> dict[str, Any]:
    temp = pathlib.Path(tempfile.mkdtemp(prefix="review-1073b-b-"))
    repo = temp / "repo"
    home = temp / "home"
    repo.mkdir(mode=0o755)
    home.mkdir(mode=0o755)
    env = dict(os.environ, HOME=str(home), XDG_CONFIG_HOME=str(home / ".config"), XDG_STATE_HOME=str(home / ".state"), XDG_CACHE_HOME=str(home / ".cache"), XDG_RUNTIME_DIR=str(home), NODE=os.environ.get("NODE", "node"), GIT_NO_REPLACE_OBJECTS="1")
    server = None
    launch: list[str] | None = None
    try:
        server, ssh_args, target = sshd(temp)
        common_files(repo)
        gate = temp / "gate"
        gate.write_text("hold\n")
        gate.chmod(0o666)
        gate_literal = json.dumps(str(gate))
        source = (
            "import {test,expect} from 'vitest';import {load} from './lib/load.mjs';"
            "import {appendFileSync,existsSync} from 'node:fs';"
            + witness_js("B")
            + "test('missed name',async()=>{const before=await load('gen/deep/m.mjs');"
            "expect(before).toBe(0);appendFileSync('remote-proof.jsonl',JSON.stringify({missed:before,at:Date.now()})+'\\n');"
            + f"while(existsSync({gate_literal}))await new Promise(r=>setTimeout(r,10));}});\n"
        )
        setup_vitest(repo, "5.0.3", source)
        subprocess.run(["git", "init", "-q"], cwd=repo, check=True)
        subprocess.run(["git", "add", "."], cwd=repo, check=True)
        install = run(["pnpm", "install", "--ignore-scripts", "--no-frozen-lockfile"], repo, env, 180)
        if install["code"] != 0:
            raise RuntimeError(install)
        calls = start_daemon(repo, side, env, target, ssh_args)
        launch = side_command(side, env)
        witness: list[dict[str, Any]] = []
        gate_wait = time.monotonic()
        while time.monotonic() - gate_wait < 60:
            witness = remote_witness(ssh_args, target, repo, env)
            if any(row.get("kind") == "B" for row in witness):
                break
            time.sleep(0.1)
        (repo / "gen/deep").mkdir(parents=True)
        (repo / "gen/deep/m.mjs").write_text("export default 2;\n")
        gate.unlink()
        waited = run([*launch, "status", "--wait", "60000", "--json", "a.test.mjs"], repo, env, 90)
        calls.append(waited)
        stored = json.loads(waited["stdout"])
        final = {row.get("path"): {"state": row.get("state"), "verdict": row.get("verdict")} for row in status_rows(stored)}
        plain = run(["pnpm", "exec", "vitest", "run", "--reporter=json"], repo, env, 120)
        calls.append(plain)
        witness = remote_witness(ssh_args, target, repo, env)
        if not witness or any(row["user"] != "guest" for row in witness):
            raise AssertionError({"remoteWitness": witness})
        return {"side": side, "round": round_no, "sourceSha": (ARTIFACTS / side / "source-sha.txt").read_text().strip(), "testFiles": base_files(repo), "stored": final, "plainExit": plain["code"], "remoteWitness": witness, "createdAfterSync": True, "calls": calls}
    finally:
        if launch is not None:
            run([*launch, "stop"], repo, env, 30)
        if server is not None:
            server.terminate()
            try:
                server.wait(5)
            except subprocess.TimeoutExpired:
                server.kill()
        shutil.rmtree(temp, ignore_errors=True)


def run_c(side: str, round_no: int) -> dict[str, Any]:
    temp = pathlib.Path(tempfile.mkdtemp(prefix="review-1073b-c-"))
    repo = temp / "repo"
    home = temp / "home"
    repo.mkdir(mode=0o755)
    home.mkdir(mode=0o755)
    env = dict(os.environ, HOME=str(home), XDG_CONFIG_HOME=str(home / ".config"), XDG_STATE_HOME=str(home / ".state"), XDG_CACHE_HOME=str(home / ".cache"), XDG_RUNTIME_DIR=str(home), NODE=os.environ.get("NODE", "node"), GIT_NO_REPLACE_OBJECTS="1")
    server = None
    launch: list[str] | None = None
    try:
        server, ssh_args, target = sshd(temp)
        common_files(repo)
        package = json.loads((repo / "package.json").read_text())
        package["devDependencies"] = {"jest": "30.2.0"}
        (repo / "package.json").write_text(json.dumps(package) + "\n")
        for index in range(2000):
            (repo / f"fixture-{index:04d}.test.mjs").write_text("export {};\n")
        source = (
            "import {test} from 'node:test';import {mkdtempSync,writeFileSync,rmSync} from 'node:fs';"
            "import {tmpdir} from 'node:os';import {join} from 'node:path';import {pathToFileURL} from 'node:url';"
            f"{witness_js('C-node')}test('node computed imports',async()=>{{for(let i=0;i<100;i++){{const d=mkdtempSync(join(tmpdir(),'review-1073b-c-'+crypto.randomUUID()+'-'));"
            "const file=join(d,'m-'+crypto.randomUUID()+'.mjs');writeFileSync(file,'export default 1');await import(pathToFileURL(file).href);rmSync(d,{recursive:true,force:true})}}});\n"
        )
        (repo / "node.test.mjs").write_text(source)
        (repo / "jest.test.cjs").write_text(
            "const {test,expect}=require('@jest/globals');const {mkdtempSync,writeFileSync,rmSync}=require('node:fs');"
            "const {tmpdir}=require('node:os');const {join}=require('node:path');const {createRequire}=require('node:module');"
            f"const req=createRequire(__filename);test('jest computed requires',()=>{{for(let i=0;i<100;i++){{const d=mkdtempSync(join(tmpdir(),'review-1073b-j-'+require('node:crypto').randomUUID()+'-'));"
            "const file=join(d,'m-'+require('node:crypto').randomUUID()+'.cjs');writeFileSync(file,'module.exports=1');expect(req(file)).toBe(1);rmSync(d,{recursive:true,force:true})}});"
            f"require('node:fs').appendFileSync('remote-proof.jsonl',JSON.stringify({{kind:'C-jest',user:require('node:os').userInfo().username,host:require('node:os').hostname(),"
            "testFiles:require('node:child_process').execFileSync('git',['ls-files','-z']).toString().split('\\0').filter(Boolean).length,at:Date.now()}})+'\\n');});\n"
        )
        subprocess.run(["git", "init", "-q"], cwd=repo, check=True)
        subprocess.run(["git", "add", "."], cwd=repo, check=True)
        install = run(["pnpm", "install", "--ignore-scripts", "--no-frozen-lockfile"], repo, env, 240)
        if install["code"] != 0:
            raise RuntimeError(install)
        calls = start_daemon(repo, side, env, target, ssh_args)
        launch = side_command(side, env)
        waited = run([*launch, "status", "--wait", "60000", "--json", "node.test.mjs", "jest.test.cjs"], repo, env, 120)
        calls.append(waited)
        payload = json.loads(waited["stdout"])
        stored = {row.get("path"): {"state": row.get("state"), "verdict": row.get("verdict")} for row in status_rows(payload)}
        witness = remote_witness(ssh_args, target, repo, env)
        if not witness or any(row["user"] != "guest" for row in witness):
            raise AssertionError({"remoteWitness": witness})
        return {"side": side, "round": round_no, "sourceSha": (ARTIFACTS / side / "source-sha.txt").read_text().strip(), "testFiles": base_files(repo), "stored": stored, "remoteWitness": witness, "calls": calls}
    finally:
        if launch is not None:
            run([*launch, "stop"], repo, env, 30)
        if server is not None:
            server.terminate()
            try:
                server.wait(5)
            except subprocess.TimeoutExpired:
                server.kill()
        shutil.rmtree(temp, ignore_errors=True)


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--rounds", type=int, default=2)
    args = parser.parse_args()
    all_rows: list[dict[str, Any]] = []
    sides = ["base", "head", "stable"]
    for round_no in range(args.rounds):
        for side in sides:
            for version in ("4.1.10", "5.0.3"):
                all_rows.append(run_vitest(side, version, round_no))
            all_rows.append(run_b(side, round_no))
            all_rows.append(run_c(side, round_no))
    output = EVIDENCE / "probe.json"
    output.write_text(json.dumps({"base": BASE_SHA, "head": HEAD_SHA, "stable": STABLE_SHA, "rows": all_rows}, indent=2))
    print(output)


if __name__ == "__main__":
    main()
