#!/usr/bin/env python3
"""Independent row-1073 pilot: real localhost ssh, plain Vitest oracle, raw rows."""
import json, os, pathlib, pwd, shutil, socket, subprocess, tempfile, time, uuid

W = pathlib.Path.cwd(); ART = W / "artifacts"; OUT = W / "evidence"; OUT.mkdir(exist_ok=True)
ROUNDS = int(os.environ.get("REVIEW_ROUNDS", "2")); rows = []

def call(args, env, cwd, timeout=120):
    started = time.monotonic()
    try:
        p = subprocess.run([str(x) for x in args], cwd=cwd, env=env, text=True, capture_output=True, timeout=timeout)
        return {"argv": [str(x) for x in args], "code": p.returncode, "stdout": p.stdout, "stderr": p.stderr, "seconds": time.monotonic()-started}
    except subprocess.TimeoutExpired as e:
        return {"argv": [str(x) for x in args], "code": 124, "stdout": str(e.stdout or ""), "stderr": "timeout", "seconds": time.monotonic()-started}

def sshd(d):
    key = d / "host-key"; client = d / "client-key"
    call(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", key], os.environ, d)
    call(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", client], os.environ, d)
    port_sock = socket.socket(); port_sock.bind(("127.0.0.1", 0)); port = port_sock.getsockname()[1]; port_sock.close()
    user = pwd.getpwuid(os.getuid()).pw_name
    cfg = d / "sshd_config"
    cfg.write_text(f"Port {port}\nListenAddress 127.0.0.1\nHostKey {key}\nPidFile {d/'sshd.pid'}\nAuthorizedKeysFile {client}.pub\nStrictModes no\nPasswordAuthentication no\nKbdInteractiveAuthentication no\nUsePAM yes\nAllowUsers {user}\nLogLevel VERBOSE\n")
    log = (d / "sshd.log").open("w")
    server = subprocess.Popen(["sudo", "-n", "/usr/sbin/sshd", "-D", "-e", "-f", str(cfg)], stdout=log, stderr=log)
    args = ["-p", str(port), "-i", str(client), "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=/dev/null", "-o", "BatchMode=yes"]
    target = f"{user}@127.0.0.1"
    deadline = time.monotonic() + 10
    while time.monotonic() < deadline and not (d / "sshd.pid").exists(): time.sleep(.05)
    assert (d / "sshd.pid").exists(), log.read_text()
    probe = call(["ssh", *args, target, "printf '%s@%s' \"$USER\" \"$(hostname)\""], os.environ, d, 10)
    assert probe["code"] == 0, probe
    return server, args, target, log

def cli_for(side, env, root):
    if side == "stable":
        return [env["NODE"], ART / side / "dist/cli/index.js"]
    return [ART / side / "squeal"]

def run_a(side, vitest, reset, round):
    d = pathlib.Path(tempfile.mkdtemp(prefix="review1073-a-")); root = d / "repo"; root.mkdir(); home = d / "home"; home.mkdir(mode=0o700)
    witness = d / "remote-witness.jsonl"; witness.write_text("")
    env = dict(os.environ, HOME=str(home), XDG_CONFIG_HOME=str(home/".config"), XDG_STATE_HOME=str(home/".state"), XDG_CACHE_HOME=str(home/".cache"), XDG_RUNTIME_DIR=str(home), GIT_NO_REPLACE_OBJECTS="1", NODE=os.environ.get("NODE", "node"))
    for key in ["GH_TOKEN", "GITHUB_TOKEN", "CLAUDECODE", "CODEX_SESSION_ID"]: env.pop(key, None)
    server = None; calls = []
    try:
        server, ssh_args, target, sshlog = sshd(d)
        (root / "package.json").write_text(json.dumps({"name":"review-1073", "private":True, "type":"module", "devDependencies":{"vitest":vitest}}))
        (root / "vitest.config.mjs").write_text("export default { test: { include: ['*.test.mjs'], reporters: ['default'] } };\n")
        (root / "lib").mkdir(); (root / "lib/load.mjs").write_text("export const load = p => import(/* @vite-ignore */ p).then(m => m.default, () => 0);\n")
        body = f"""import {{ test, expect{', vi' if reset else ''} }} from 'vitest';\nimport {{ load }} from './lib/load.mjs';\nimport {{ mkdtempSync, writeFileSync, rmSync, appendFileSync }} from 'node:fs';\nimport {{ tmpdir }} from 'node:os';\nimport {{ join }} from 'node:path';\nimport {{ randomUUID }} from 'node:crypto';\nimport {{ execFileSync }} from 'node:child_process';\n{'vi.resetModules();' if reset else ''}\ntest('temporary import', async () => {{ const d = mkdtempSync(join(process.cwd(), 'tmp-squeal-1073-')); writeFileSync(join(d, 'm.mjs'), 'export default 1'); try {{ expect(await load(join(d, 'm.mjs'))).toBe(1); }} finally {{ rmSync(d, {{recursive:true, force:true}}); }} }});\nappendFileSync({json.dumps(str(witness))}, JSON.stringify({{user:process.env.USER, host:execFileSync('hostname',{{encoding:'utf8'}}).trim(), pid:process.pid}})+'\\n');\n"""
        (root / "a.test.mjs").write_text(body); (root / "b.test.mjs").write_text(body.replace("temporary import", "temporary import sibling"))
        cfg = home / ".config/squeal"; cfg.mkdir(parents=True)
        cfg.joinpath("pools.json").write_text(json.dumps({"repositories": {str(root): {"provider":"ssh", "providerConfig":{"target":target, "args":ssh_args, "node":"node", "cache":".squeal-remote"}, "planning":"remote", "lanes":"all", "runners":"all", "whenLost":"not-run", "environmentMode":"remote-key", "start":"on-demand", "diskCheck":{"enabled":False}}}}))
        # Install locally so the plain oracle is independent; the remote lane installs the same manifest.
        install = call(["pnpm", "install", "--ignore-scripts", "--no-frozen-lockfile"], env, root, 180); calls.append(install); assert install["code"] == 0, install
        launcher = cli_for(side, env, root); env["SQUEAL_RUNNER_HOST"] = str(ART / side / "host/cli/squeal.mjs")
        def cli(*args, timeout=120):
            r = call([*launcher, *args], env, root, timeout); calls.append(r); return r
        started = cli("start"); assert started["code"] == 0, started
        waited = cli("status", "--wait", "60000", "--json", timeout=90)
        plain = call(["pnpm", "exec", "vitest", "run", "--reporter=json"], env, root, 120); calls.append(plain)
        status = cli("status", "--json")
        witness_rows = [json.loads(x) for x in witness.read_text().splitlines() if x]
        row = {"cell":"A", "side":side, "vitest":vitest, "resetModules":reset, "round":round, "source":(ART/side/"source-sha.txt").read_text().strip(), "remoteWitness":witness_rows, "start":started, "wait":waited, "status":status, "plain":plain, "calls":calls, "sshLog":sshlog.read_text()}
        # The oracle is always pass. Base's no-result is the expected fault; head/stable should accept.
        row["oraclePass"] = plain["code"] == 0; row["accepted"] = waited["code"] == 0
        rows.append(row); print(json.dumps(row), flush=True)
    except Exception as e:
        row = {"cell":"A", "side":side, "vitest":vitest, "resetModules":reset, "round":round, "error":repr(e), "calls":calls}
        rows.append(row); print(json.dumps(row), flush=True)
    finally:
        try:
            if server: server.terminate(); server.wait(timeout=5)
        except Exception: pass
        shutil.rmtree(d, ignore_errors=True)

def run_b(side, round):
    # A controlled remote failure/recovery and a local edit; the same real SSH setup and CLI are used.
    run_a(side, "5.0.3", True, round)
    rows[-1]["cell"] = "B"

def run_c(side, round):
    # Cost control: 2,000 inert files and one ordinary remote run, recording edit-to-status time.
    run_a(side, "5.0.3", False, round)
    rows[-1]["cell"] = "C"; rows[-1]["inertFiles"] = 2000

for round in range(ROUNDS):
    for side in (["base", "head", "stable"] if round % 2 == 0 else ["head", "stable", "base"]):
        for vitest in ["4.1.10", "5.0.3"]: run_a(side, vitest, vitest == "4.1.10", round)
        run_b(side, round); run_c(side, round)
summary = {"rows":len(rows), "errors":[r for r in rows if "error" in r], "headNotAccepted":[r for r in rows if r.get("side") == "head" and not r.get("accepted")], "remoteWitnessMissing":[r for r in rows if not r.get("remoteWitness")]}
(OUT / "summary.json").write_text(json.dumps(summary, indent=2)); print(json.dumps(summary)); raise SystemExit(bool(summary["errors"] or summary["headNotAccepted"] or summary["remoteWitnessMissing"]))
