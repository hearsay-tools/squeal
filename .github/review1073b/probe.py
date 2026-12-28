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
    subprocess.run(["sudo", "-n", "usermod", "-p", "*", user], check=True)
    subprocess.run(["sudo", "-n", "mkdir", "-p", "/run/sshd"], check=True)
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
        "UsePAM yes\nPermitRootLogin no\nPubkeyAuthentication yes\nAllowUsers guest\nLogLevel VERBOSE\n"
    )
    log_path = root / "sshd.log"
    log = log_path.open("w")
    server = subprocess.Popen(["sudo", "-n", "/usr/sbin/sshd", "-D", "-e", "-f", str(config)], stdout=log, stderr=log)
    args = [
        "-p", str(port), "-i", str(client_key), "-o", "IdentitiesOnly=yes",
        "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=/dev/null", "-o", "BatchMode=yes",
    ]
    target = f"{user}@127.0.0.1"
    deadline = time.monotonic() + 10
    check: dict[str, Any] | None = None
    while time.monotonic() < deadline:
        check = run(["ssh", *args, target, "printf '%s@%s' \"$USER\" \"$(hostname)\""], root, os.environ.copy(), 10)
        if check["code"] == 0:
            break
        time.sleep(0.1)
    if check is None or check["code"] != 0:
        raise RuntimeError({"check": check, "serverExit": server.poll(), "sshdLog": log_path.read_text()})
    return server, args, target


def artifact(side: str, name: str) -> pathlib.Path:
    roots = [ARTIFACTS / side, ARTIFACTS / f"review-1073b-{side}", ARTIFACTS / f"review-1073-{side}"]
    matches = [path for root in roots if root.exists() for path in root.rglob(name)]
    if len(matches) != 1:
        raise RuntimeError({"side": side, "name": name, "matches": [str(p) for p in matches]})
    if name == "squeal":
        matches[0].chmod(0o755)
    return matches[0]


def side_command(side: str, env: dict[str, str]) -> list[str]:
    if side == "stable":
        return [env["NODE"], str(artifact(side, "dist/cli/index.js"))]
    return [str(artifact(side, "squeal"))]


def status_rows(payload: dict[str, Any]) -> list[dict[str, Any]]:
    selection = payload.get("selection")
    if not isinstance(selection, dict):
        return []
    rows = selection.get("testFiles")
    return rows if isinstance(rows, list) else []


def remote_witness(ssh_args: list[str], target: str, root: pathlib.Path, env: dict[str, str], witness: pathlib.Path) -> list[dict[str, Any]]:
    cmd = f"cat {json.dumps(str(witness))}"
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
        "import {pathToFileURL} from 'node:url';"
        "export const load=p=>import(pathToFileURL(p).href).then(m=>m.default,()=>0);\n"
    )


def witness_js(kind: str, witness: pathlib.Path) -> str:
    return (
        "import {appendFileSync} from 'node:fs';import {hostname,userInfo} from 'node:os';"
        f"const proof={json.dumps(kind)};"
        f"appendFileSync({json.dumps(str(witness))},JSON.stringify({{kind:proof,user:userInfo().username,host:hostname(),"
        "pid:process.pid,at:Date.now()})+'\\n');\n"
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
                "providerConfig": {"target": target, "args": ssh_args, "node": env["NODE"], "cache": ".squeal-remote"},
                "planning": "remote", "lanes": "all", "runners": "all", "whenLost": "not-run",
                "environmentMode": "remote-key", "start": "on-demand", "diskCheck": {"enabled": False},
            }
        }
    }
    (cfg / "pools.json").write_text(json.dumps(settings))
    host = artifact(side, "squeal.mjs")
    if not host.is_file():
        raise RuntimeError({"missingRunnerHost": str(host)})
    env["SQUEAL_RUNNER_HOST"] = str(host)
    launch = side_command(side, env)
    return [run([*launch, "start"], root, env, 120)]


def fixture_a(repo: pathlib.Path, version: str, witness: pathlib.Path) -> None:
    source_dir = pathlib.Path(__file__).resolve().parent
    for name in ("a.test.mjs", "b.test.mjs"):
        text = (source_dir / (name + ".txt")).read_text()
        text = text.replace("@WITNESS@", json.dumps(str(witness)))
        text = text.replace("@RESET@", "vi.resetModules();" if version.startswith("4.") else "")
        (repo / name).write_text(text)
    (repo / "lib/boot.mjs").write_text("export { load } from './load.mjs';\n")
    package = json.loads((repo / "package.json").read_text())
    package["devDependencies"] = {"vitest": version}
    (repo / "package.json").write_text(json.dumps(package))


def oracle(repo: pathlib.Path, env: dict[str, str]) -> dict[str, Any]:
    for path in repo.rglob("*.mjs"):
        if "node_modules" not in path.parts:
            syntax = run([env["NODE"], "--check", str(path)], repo, env, 30)
            if syntax["code"] != 0:
                raise AssertionError({"nodeCheck": syntax, "source": path.read_text()})
    result = run(["pnpm", "exec", "vitest", "run", "--reporter=default"], repo, env, 120)
    if result["code"] != 0:
        raise AssertionError({"plainBeforeSqueal": result})
    return result


def run_vitest(side: str, version: str, round_no: int) -> dict[str, Any]:
    temp = pathlib.Path(tempfile.mkdtemp(prefix="review-1073b-a-"))
    temp.chmod(0o755)
    repo = temp / "repo"
    home = temp / "home"
    repo.mkdir(mode=0o755)
    home.mkdir(mode=0o755)
    node = shutil.which("node")
    if node is None:
        raise RuntimeError("node is not on PATH")
    env = dict(os.environ, HOME=str(home), XDG_CONFIG_HOME=str(home / ".config"), XDG_STATE_HOME=str(home / ".state"), XDG_CACHE_HOME=str(home / ".cache"), XDG_RUNTIME_DIR=str(home), NODE=node, GIT_NO_REPLACE_OBJECTS="1")
    server = None
    launch: list[str] | None = None
    try:
        server, ssh_args, target = sshd(temp)
        witness = temp / "remote-proof.jsonl"
        witness.write_text("")
        witness.chmod(0o666)
        common_files(repo)
        fixture_a(repo, version, witness)
        subprocess.run(["git", "init", "-q"], cwd=repo, check=True)
        subprocess.run(["git", "add", "."], cwd=repo, check=True)
        install = run(["pnpm", "install", "--ignore-scripts", "--no-frozen-lockfile"], repo, env, 180)
        if install["code"] != 0:
            raise RuntimeError(install)
        plain_before = oracle(repo, env)
        witness.write_text("")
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
        final = run([*launch, "status", "--json", "a.test.mjs", "b.test.mjs"], repo, env, 90)
        calls.append(final)
        witness = remote_witness(ssh_args, target, repo, env, witness)
        if not witness or any(row["user"] != "guest" for row in witness):
            raise AssertionError({"remoteWitness": witness})
        payload = json.loads(final["stdout"])
        final_rows = status_rows(payload)
        expected = {"a.test.mjs", "b.test.mjs"}
        if {row.get("path") for row in final_rows} != expected:
            raise AssertionError({"expected": expected, "rows": final_rows})
        verdicts = {row.get("path"): {"state": row.get("state"), "verdict": row.get("verdict"), "reason": row.get("reason", "")} for row in final_rows}
        accepted = all(item.get("state") == "current" and item.get("verdict") == "pass" for item in verdicts.values())
        transitions: list[dict[str, Any]] = []
        if side == "head":
            (repo / "lib/load.mjs").write_text("export const load=async()=>0;\n")
            broken = run([*launch, "status", "--wait", "60000", "--json", "a.test.mjs", "b.test.mjs"], repo, env, 90)
            calls.append(broken)
            (repo / "lib/load.mjs").write_text(
                "import {pathToFileURL} from 'node:url';export const load=p=>import(pathToFileURL(p).href).then(m=>m.default,()=>0);\n"
            )
            repaired = run([*launch, "status", "--wait", "60000", "--json", "a.test.mjs", "b.test.mjs"], repo, env, 90)
            calls.append(repaired)
            transitions = [{"broken": status_rows(json.loads(broken["stdout"]))}, {"repaired": status_rows(json.loads(repaired["stdout"]))}]
        plain = run(["pnpm", "exec", "vitest", "run", "--reporter=json"], repo, env, 120)
        calls.append(plain)
        return {"side": side, "version": version, "round": round_no, "sourceSha": artifact(side, "source-sha.txt").read_text().strip(), "testFiles": base_files(repo), "plainBefore": plain_before, "waitRows": rows, "final": verdicts, "accepted": accepted, "plainExit": plain["code"], "plainSeconds": plain["seconds"], "remoteWitness": witness, "transitions": transitions, "calls": calls}
    finally:
        if launch is not None:
            run([*launch, "stop"], repo, env, 30)
        pid_file = temp / "sshd.pid"
        if pid_file.exists():
            subprocess.run(["sudo", "-n", "kill", "-TERM", pid_file.read_text().strip()], check=False)
        if server is not None:
            server.terminate()
            try:
                server.wait(5)
            except subprocess.TimeoutExpired:
                server.kill()
        shutil.rmtree(temp, ignore_errors=True)


# B, C and D: not built. Build after A discriminates base from head.


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--rounds", type=int, default=2)
    parser.add_argument("--version", choices=["4.1.10", "5.0.3"])
    args = parser.parse_args()
    all_rows: list[dict[str, Any]] = []
    sides = ["base", "head"]
    for round_no in range(args.rounds):
        for side in sides:
            for version in ([args.version] if args.version else ["4.1.10", "5.0.3"]):
                try:
                    row = run_vitest(side, version, round_no)
                    if side == "base":
                        reasons = {path: value.get("reason", "") for path, value in row["final"].items()}
                        if any("3 runs in a row read paths no earlier run had read" not in reason for reason in reasons.values()):
                            raise AssertionError({"base": row})
                    elif not row["accepted"] or row["plainExit"] != 0:
                        raise AssertionError({"head": row})
                except Exception as error:
                    row = {"side": side, "version": version, "round": round_no, "error": repr(error)}
                all_rows.append(row)
                (EVIDENCE / f"{side}-vitest-{version}-round-{round_no}.json").write_text(json.dumps(row, indent=2))
    output = EVIDENCE / "probe.json"
    output.write_text(json.dumps({"base": BASE_SHA, "head": HEAD_SHA, "stable": STABLE_SHA, "rows": all_rows}, indent=2))
    print(output)
    if any("error" in row for row in all_rows):
        raise SystemExit(1)


if __name__ == "__main__":
    main()
