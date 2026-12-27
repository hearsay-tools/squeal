"""032-1041: the forced order through the real CLI. A stop during the first run
of a file that fails, and a publication during its second run."""
import json, os, shutil, sqlite3, subprocess as sp, sys, time
from pathlib import Path
HERE = Path(os.environ["GITHUB_WORKSPACE"]); WORK = Path(os.environ["RUNNER_TEMP"]) / "c"
V, RUNNER, COVER = sys.argv[1], sys.argv[2], sys.argv[3] == "cov"; KILL = "kill" in sys.argv[4:]; EDIT = "edit" in sys.argv[4:]
D = WORK / f"{V}-{RUNNER}-{'-'.join(sys.argv[3:])}"; W = D / "w"; W.mkdir(parents=True); (D / "tmp").mkdir()
BIN = HERE / "binaries" / V / "squeal"; NODE = shutil.which("node"); PY = str(HERE / "tools/venv/bin/python")
GIT = {f"GIT_{a}_{b}": v for a in ("AUTHOR", "COMMITTER") for b, v in (("NAME", "r"), ("EMAIL", "r@example.test"))}
ENV = {**os.environ, **GIT, "SQUEAL_RUNNER_HOST": str(HERE / "binaries" / V / "dist/cli/squeal.mjs"), "TMPDIR": str(D / "tmp"), "PYTHONDONTWRITEBYTECODE": "1"}
X, Y = ("test_x.py", "test_y.py") if RUNNER == "pytest" else ("x.test.mjs", "y.test.mjs")
RUNS = D / "runs"
def hold(n): return D / f"hold{n}"
def say(what, x): print("ROW", json.dumps({"v": V, "runner": RUNNER, "cov": COVER, "what": what, "is": x}).replace(str(W), "<project>"), flush=True)
def cli(*a, timeout=90):
    t = time.monotonic(); r = sp.run([str(BIN), *a], cwd=W, env=ENV, capture_output=True, text=True, timeout=timeout)
    return {"exit": r.returncode, "s": round(time.monotonic() - t, 1), "out": r.stdout[-1500:], "err": r.stderr[-500:]}
def q(sql):
    try:
        c = sqlite3.connect(f"file:{W / '.git/squeal/store.sqlite'}?mode=ro", uri=True, timeout=2)
        try: return c.execute(sql).fetchall()
        finally: c.close()
    except sqlite3.Error as e: return [repr(e)]
def rows(): return q("select path,revision,pending from test_file_keys order by path")
def states(): return q("select c.test_path,c.kind,k.outcome,k.validity from known_states k join checks c on c.id=k.check_id order by 1,2")
def looks(): return [x["pending"] for (v,) in q("select value from meta where key like 'reruns:%'") for x in json.loads(v)]
def ran(): return len(RUNS.read_bytes()) if RUNS.exists() else 0
def until(what, done, s=60):
    end = time.monotonic() + s
    while not done():
        if time.monotonic() > end: say("GAVE UP", [what, ran(), rows(), looks(), states()]); [f.unlink(missing_ok=True) for f in D.glob("hold*")]; cli("stop"); sys.exit(1)
        time.sleep(.01)
def brief():
    j = json.loads(sp.run([str(BIN), "status", "--json", "--full"], cwd=W, env=ENV, capture_output=True, text=True).stdout)
    return [j.get("testFilesByPhase"), j.get("testFileCounts")]
(W / "data.txt").write_text("1")
config = {"runner": {"tierSize": 2}, "baseline": {"onStart": "lookup-then-run-missing"}, "coverage": {"enabled": COVER}, "vitest": {"exclude": ["**/*"]}}
if RUNNER == "pytest":
    config["pytest"] = [{"name": "app", "batchSize": 1, "python": PY, "include": ["test_*.py"]}]
    (W / X).write_text(f"""import os, time
def test_works():
    with open('{RUNS}', 'a') as f: f.write('x')
    n = os.path.getsize('{RUNS}')
    while os.path.exists('{D}/hold' + str(n)): time.sleep(.01)
    assert n > 90
"""); (W / Y).write_text(f"""import os, time
def test_works():
    with open('{D}/others', 'a') as f: f.write('x')
    while os.path.exists('{D}/holdy'): time.sleep(.01)
    assert open('data.txt').read() == '1'
""")
else:
    config["nodeTest"] = [{"name": "app", "node": NODE, "include": ["*.test.mjs"]}]
    (W / X).write_text(f"""import test from 'node:test';import {{appendFileSync,existsSync,statSync}} from 'node:fs';
test('works',async()=>{{appendFileSync('{RUNS}','x');const n=statSync('{RUNS}').size;
while(existsSync('{D}/hold'+n))await new Promise(r=>setTimeout(r,10));if(n<=90)throw Error('red');}});
"""); (W / Y).write_text(f"""import test from 'node:test';import {{appendFileSync,existsSync,readFileSync}} from 'node:fs';
test('works',async()=>{{appendFileSync('{D}/others','x');
while(existsSync('{D}/holdy'))await new Promise(r=>setTimeout(r,10));if(readFileSync('data.txt','utf8')!=='1')throw Error('data');}});
""")
(W / "squeal.config.json").write_text(json.dumps(config)); (W / "package.json").write_text('{"name":"x","version":"1.0.0","private":true}')
(W / ".gitignore").write_text("node_modules\n__pycache__/\n.pytest_cache/\n"); (W / "node_modules").symlink_to(HERE / "tools/node_modules")
for a in (["init", "-q"], ["add", "-A"], ["commit", "-qm", "f"]): sp.run(["git", *a], cwd=W, env=ENV, check=True)
hold(1).touch(); hold("y").touch(); say("start", cli("start")); until("the first run", lambda: ran() == 1)
say("stop", cli("stop")); say("rows after the stop", rows()); hold(1).unlink(); hold(3).touch(); EDIT and hold(2).touch(); before = len((D / "others").read_bytes()) if (D / "others").exists() else 0
say("start", cli("start"))
if EDIT:
    # Both runs began before the edit. The other one ends in the second look.
    until("both runs", lambda: ran() == 2 and (D / "others").exists() and len((D / "others").read_bytes()) > before)
    (W / "z.txt").write_text("z"); until("the edit", lambda: q("select max(number) from revisions") == [(1,)]); time.sleep(1); hold(2).unlink()
until("the second look", lambda: ran() == 3 and (D / "others").exists() and len((D / "others").read_bytes()) > before)

if KILL:
    # Another run ends beside the second one, and then the daemon is gone.
    hold("y").unlink(); until("the other result", lambda: any(r[0] == Y and r[3] == "current" for r in states()))
    pids = [int(x.name) for x in Path("/proc").glob("[0-9]*") if os.path.exists(x / "exe") and os.readlink(x / "exe") == str(BIN) and b"--serve-live" in (x / "cmdline").read_bytes()]
    assert len(pids) == 1, pids; os.kill(pids[0], 9); time.sleep(1)
    say("kill: rows, looks", [rows(), looks(), ran()]); hold(3).unlink(); time.sleep(1); cli("start")
    until("the second look after the kill", lambda: looks() == [False]); time.sleep(3)
    say("kill: afterwards", [rows(), looks(), ran(), states(), brief()]); say("kill: status --wait 10000 FILE", cli("status", "--wait", "10000", X)["exit"]); cli("stop"); sys.exit(0)
hold("y").unlink(); until("the other result", lambda: any(r[0] == Y and r[3] == "current" for r in states())); say("rows during the second look", rows())
hold(3).unlink(); until("the end of the second look", lambda: looks() == [False]); time.sleep(3)
say("rows after it", rows()); say("results after it", states()); say("status", brief())
say("status --wait 20000", cli("status", "--wait", "20000")); say("status --wait 10000 FILE", cli("status", "--wait", "10000", X)); say("status FILE", cli("status", X))
say("rows", rows()); say("run --all --wait 30000", cli("run", "--all", "--wait", "30000")); say("runs", ran()); say("run FILE --wait", cli("run", X, "--wait", "30000")); say("runs", ran()); say("rows", rows())
say("status", brief())
say("stop", cli("stop")); say("start", cli("start")); time.sleep(5); say("rows after a restart", rows()); say("status after a restart", brief()); say("status --wait after a restart", cli("status", "--wait", "20000")); say("stop", cli("stop"))
