# TEMPORARY (032-1051): unchanged starts with a linked install. usage: linked-start.py <n> <tree with node_modules> <name=binary or .mjs>...
import json, os, shutil, statistics as st, subprocess as sp, sys, tempfile, time
n, src, bins = int(sys.argv[1]), os.path.realpath(sys.argv[2]), [b.split("=") for b in sys.argv[3:]]
node = shutil.which("node")
class Repo:
    def __init__(self, b, kind, link):
        self.home = home = tempfile.mkdtemp(prefix="ls-", dir="/tmp"); os.chmod(home, 0o700)
        self.root = r = home + "/repo"; os.makedirs(r + "/tests")
        self.env = {"PATH": os.path.dirname(node) + ":/usr/bin:/bin", "HOME": home, "TMPDIR": home, "XDG_RUNTIME_DIR": home}
        self.lead = [node, b] if b.endswith(".mjs") else [b]
        if not b.endswith(".mjs"): self.env["SQUEAL_RUNNER_HOST"] = os.environ["HOST"]
        if kind == "small":
            at = home + "/shared" if link else r + "/node_modules"; os.makedirs(at + "/dep")
            for f, t in {"dep/index.js": "", "dep/package.json": '{"name":"dep","version":"1.0.0"}', ".package-lock.json": '{"packages":{"node_modules/dep":{"version":"1.0.0"}}}'}.items(): open(at + "/" + f, "w").write(t)
        else:
            at = src + "/node_modules"
            for f in ("package.json", "pnpm-lock.yaml"): shutil.copy(src + "/" + f, r)
            open(r + "/vitest.config.mjs", "w").write("export default{test:{include:['tests/*.test.mjs'],maxWorkers:2,watch:false}};\n")
            if not link: sp.run(["cp", "-a", at, r + "/node_modules"], check=True)
        if link: os.symlink(at, r + "/node_modules")
        open(r + "/.gitignore", "w").write("node_modules\n")
        c = {"baseline": {"onStart": "lookup-only"}, "coverage": {"enabled": False}, "lint": {"enabled": False}, "complexity": {"enabled": False}}
        if kind != "vitest": c["nodeTest"] = [{"name": "app", "include": ["tests/*.test.mjs"]}]
        if kind == "two lanes": c["vitest"] = {"exclude": ["**/*"]}
        open(r + "/squeal.config.json", "w").write(json.dumps(c))
        lead = "import{test}from'vitest';" if kind == "vitest" else "import{test}from'node:test';"
        for i in range(30): open(r + f"/tests/t{i:02}.test.mjs", "w").write(lead + f"test('f{i}',()=>{{}});\n")
        for g in (["init", "-q"], ["add", "."], ["-c", "user.name=T", "-c", "user.email=t@example.org", "commit", "-qm", "x"]): sp.run(["git"] + g, cwd=r, env=self.env, check=True)
        self("start"); p = self("run", "--all", "--wait", "60000")[1]; assert p.returncode == 0, p.stdout + p.stderr
        time.sleep(1); self.rows = []
    def __call__(self, *a):
        t = time.time(); p = sp.run(self.lead + list(a), cwd=self.root, env=self.env, capture_output=True, text=True); return (time.time() - t) * 1000, p
    def round(self):
        self("stop"); a, b = self("start"), self("status")
        self.rows.append((a[0], b[0], "all 30 test files current" in a[1].stdout, "all 30 test files current" in b[1].stdout))
        time.sleep(2.5)  # the first whole inventory
def ms(x): x = sorted(x); return f"{st.median(x):.0f}/{x[int(.95 * len(x))]:.0f}"
KINDS = (("vitest", True), ("two lanes", True), ("small", True), ("vitest", False), ("small", False))
for kind, link in [KINDS[int(os.environ["KIND"])]] if "KIND" in os.environ else KINDS:
    repos = []
    try:
        for name, b in bins: repos.append((name, Repo(b, kind, link)))
        for _ in range(n):
            for _, r in repos: r.round()
        for name, r in repos:
            w = r.rows; print(f"START {kind}, {'linked' if link else 'real'}, {name}: n={len(w)} start {ms([x[0] for x in w])} ms, status after {ms([x[1] for x in w])}; all current: start {sum(x[2] for x in w)}, status {sum(x[3] for x in w)}", flush=True)
    finally:
        for _, r in repos: r("stop"); shutil.rmtree(r.home, ignore_errors=True)
