import json, sys, os, time, pathlib, tempfile, subprocess as sp, sqlite3, shutil, traceback, statistics, collections

P = pathlib.Path
ROOT = P.cwd()
TMP = P(os.environ["TMPDIR"])
node = shutil.which("node")
vt = (ROOT / "head/node_modules/vitest").resolve()
version = json.loads((vt / "package.json").read_text())["version"]
N = 3000
print("VITEST", version, "FILES", N)


def fixture(side, roundn):
    home = P(tempfile.mkdtemp(dir=TMP))
    roots = [home / x for x in ("r", "r2", "r3")]
    root = roots[0]
    root.mkdir()
    plugin = ROOT / side / "plugins/claude-code"
    bundle = plugin / "dist/cli/squeal.mjs"
    cmd = (
        [node, str(bundle)]
        if side == "stable"
        else [str(ROOT / side / "rust/target/release/squeal")]
    )
    log = home / "calls"
    store = root / ".git/squeal/store.sqlite"
    c = None
    env = {
        "PATH": os.environ["PATH"],
        "HOME": str(home),
        "TMPDIR": str(home),
        "XDG_CONFIG_HOME": str(home / ".config"),
        "XDG_CACHE_HOME": str(home / ".cache"),
        "XDG_DATA_HOME": str(home / ".local/share"),
        "XDG_RUNTIME_DIR": str(home),
        "GIT_CONFIG_NOSYSTEM": "1",
        "GIT_NO_REPLACE_OBJECTS": "1",
        "LANG": "C.UTF-8",
        "CLAUDE_PLUGIN_ROOT": str(plugin),
        "CLAUDE_PLUGIN_DATA": str(home / "plugin-data"),
        "SQUEAL_RUNNER_HOST": str(bundle),
        "RAYON_NUM_THREADS": "2",
        "TOKIO_WORKER_THREADS": "2",
        "CLAUDE_CODE_SESSION_ATTENDED": "1",
        "SQUEAL_WAITER_TIMEOUT_MS": "50",
        "SQUEAL_HOOK_DEBUG": "1",
    }

    def put(path, data):
        p = root / path
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(data if isinstance(data, str) else json.dumps(data))

    def run(r, args, data=""):
        x = sp.run(args, cwd=r, env=env, input=data, capture_output=True, text=True, timeout=95)
        return x.returncode, (x.stdout + x.stderr).replace(str(home), "HOME").replace(
            str(ROOT), "SRC"
        )

    def git(*args):
        code, text = run(
            root, ["git", "-c", "user.name=probe", "-c", "user.email=test@example.invalid", *args]
        )
        assert code == 0, text
        return text.strip()

    def cli(*a, r=root):
        return run(r, cmd + list(a))

    def hook(h="post-tool-batch"):
        args = (
            [node, str(plugin / f"dist/{h}.mjs")]
            if side == "stable"
            else cmd + ["hook", "claude-code", h]
        )
        data = json.dumps(
            dict(
                session_id="probe",
                source="startup",
                edited=True,
                cwd=str(root),
                hook_event_name="SessionStart" if h == "session-start" else "PostToolBatch",
            )
        )
        start = time.monotonic()
        rc, text = run(root, args, data)
        ms = round(1000 * (time.monotonic() - start), 2)
        assert rc == 0, (rc, text)
        return ms, text

    def q(sql):
        return c.execute(sql).fetchall()

    def counts():
        return q("select count(*),sum(key is null) from test_file_keys group by worktree_id")

    def wait(pred, sec=70):
        end = time.monotonic() + sec
        while time.monotonic() < end:
            if pred():
                return True
            time.sleep(0.2)
        return False

    def ready(k=3):
        rows = counts()
        return len(rows) == k and all(n == N and not null for n, null in rows)

    def ensure(k=3):
        if not wait(lambda: ready(k)):
            raise AssertionError((counts(), cli("status", "--full", r=roots[k - 1])[1][:670]))

    def named():
        return cli("run", "tests", "f1.test.mjs", "--wait", "30000")

    def calls():
        return log.read_text().splitlines() if log.exists() else []

    def snap():
        return [
            counts(),
            q("select coalesce(sum(n),0) from (select count(*) n from runs)")[0][0],
            len(calls()),
        ]

    def batch(kind):
        series = []
        messages = []
        seen = []
        before = time.monotonic()
        for i in range(10):
            ms, text = hook()
            series.append(ms)
            if text:
                messages.append((i + 1, text[:550]))
        elapsed = round((time.monotonic() - before) * 1000, 2)
        print(
            "WALL",
            json.dumps(
                [
                    side,
                    roundn,
                    kind,
                    series,
                    max(series),
                    round(sum(series), 2),
                    elapsed,
                    snap(),
                    messages,
                ]
            ),
        )
        ensure()
        time.sleep(0.65)
        if kind != "quiet":
            sha = git("rev-parse", "HEAD")
            reports = lambda: q("select value from meta where key like 'commit-reports:%'")
            seen = any(json.loads(v)["seen"] == sha for (v,) in reports())
            print("AFTER", side, roundn, kind, seen, sha[:8], snap(), calls()[-4:])
            if not seen:
                print("STATUS", cli("status", "--full")[1][:340])
                time.sleep(2)
        return series

    try:
        put(".gitignore", "node_modules/\n")
        put(
            "package.json",
            dict(name="fixture", private=True, type="module", devDependencies={"vitest": version}),
        )
        put(
            "squeal.config.json",
            {
                "coverage": {"enabled": False},
                "complexity": {"enabled": False},
                "baseline": {"onStart": "lookup-only"},
            },
        )
        put(
            "vitest.config.mjs",
            "export default {test:{include:['*.test.mjs'],pool:'forks',maxWorkers:2}};",
        )
        for i in range(N):
            put(f"f{i}.test.mjs", "import {it} from 'vitest';it('ok',()=>{});")
        put(
            "f1.test.mjs",
            r"""import {it,expect} from 'vitest';import fs from 'node:fs';import n from './value.mjs'; it('check n',()=>{fs.appendFileSync('../calls',n+'\n');expect(n,'bad-branch-input').toBeGreaterThan(0)})""",
        )
        put("value.mjs", "export default 1;")
        git("init", "-qb", "main")
        git("add", ".")
        git("commit", "-qm", "initial")
        git("switch", "-qc", "other")
        put("value.mjs", "export default -1;")
        git("commit", "-qam", "negative")
        git("switch", "-q", "main")
        for r in roots[1:]:
            git("worktree", "add", "-q", "--detach", str(r))
        print("START", side, roundn)
        for k, r in enumerate(roots, 1):
            (r / "node_modules").mkdir()
            (r / "node_modules/vitest").symlink_to(vt, target_is_directory=True)
            (r / "node_modules/.package-lock.json").write_text(
                json.dumps(
                    dict(
                        name="fixture",
                        lockfileVersion=3,
                        packages={"node_modules/vitest": {"version": version}},
                    )
                )
            )
            s = time.monotonic()
            started = cli("start", r=r)
            assert started[0] == 0, started
            if k == 1:
                c = sqlite3.connect("file:" + str(store) + "?mode=ro", uri=True)
            ensure(k)
            print("READY", side, roundn, k, round(time.monotonic() - s, 2), snap())
        print("SESSION", side, roundn, hook("session-start")[1][:225])
        time.sleep(1)
        initial = named()
        assert initial[0] == 0 and "1" in calls(), (initial, calls())
        ensure()
        time.sleep(0.8)
        hook()
        batch("quiet")
        put("value.mjs", "export default 2;")
        assert wait(lambda: "2" in calls(), 20), (calls(), cli("status", "--full")[1][:430])
        edited = named()
        assert edited[0] == 0, edited
        ensure()
        git("add", "value.mjs")
        git("commit", "-qm", "two")
        batch("edit")
        git("commit", "-qm", "empty", "--allow-empty")
        batch("empty")
        git("commit", "--amend", "--allow-empty", "-qm", "amended")
        batch("amend")
        git("switch", "-q", "other")
        batch("switch")
        check = named()
        print("CANARY", side, roundn, check[0], check[1][:220], calls()[-6:])
        assert check[0] == 1 and "bad-branch-input" in check[1] and "-1" in calls(), check
        for l in (store.parent / "logs").glob("daemon*.log"):
            for line in l.read_text(errors="replace").splitlines():
                if "moved HEAD" in line:
                    print("SLOW", side, roundn, line[:270])
    finally:
        if c:
            c.close()
        for r in roots:
            if r.exists():
                cli("stop", "--until-start", r=r)
        shutil.rmtree(home, ignore_errors=True)


failed = []
for i in range(3):
    for side in [
        ("head", "beta", "stable"),
        ("stable", "head", "beta"),
        ("beta", "stable", "head"),
    ][i]:
        try:
            fixture(side, i)
        except Exception as e:
            traceback.print_exc()
            failed.append((side, i))
    if len(failed) >= 2:
        break
print("INVALID", failed)
assert not failed
