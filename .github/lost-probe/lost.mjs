// node lost.mjs <beta|stable> <install> <scenario> <rounds> <out.json> [whenFull] [files]
// Scenarios: control, run, listing, twice, second. A remote machine is lost while a run is on it, and is back later.
import { execFileSync, spawn } from "node:child_process";
import { appendFileSync, chmodSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
const [kind, install, scenario, rounds, out, whenFull = "wait", files = "24"] = process.argv.slice(2);
const DOWN = Number(process.env.DOWN_MS ?? 8000), LIMIT = Number(process.env.LIMIT_MS ?? 240000);
const here = import.meta.dirname, N = Number(files);
const bin = kind === "beta" ? join(install, "bin/squeal") : join(install, "bin/squeal");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const put = (root, path, text) => { mkdirSync(dirname(join(root, path)), { recursive: true }); writeFileSync(join(root, path), text); };

function bed(round) {
  const work = mkdtempSync(join(tmpdir(), "lost-")); chmodSync(work, 0o700);
  const root = join(work, "project"), machines = join(work, "m");
  for (const d of ["home", "run", "bin", "m", "project"]) mkdirSync(join(work, d), { mode: 0o700 });
  copyFileSync(join(here, "ssh.sh"), join(work, "bin/ssh")); chmodSync(join(work, "bin/ssh"), 0o755);
  const env = { PATH: `${join(work, "bin")}:${dirname(process.execPath)}:/usr/bin:/bin`, HOME: join(work, "home"), XDG_RUNTIME_DIR: join(work, "run"),
    LANG: "C.UTF-8", USER: "me", LOST_BED: machines, LOST_PATH: `${dirname(process.execPath)}:/usr/bin:/bin`, TMPDIR: join(work, "run") };
  const pool = (target) => ({ target, maxLeases: 1, runners: ["node-test"], lanes: "all", planning: "remote", whenLost: "not-run", diskCheck: { enabled: false } });
  const pools = { one: pool("one") }; if (scenario.endsWith("second")) pools.two = pool("two");
  const settings = { pools, repositories: { [root]: { stack: Object.keys(pools), start: "on-demand", whenFull } } };
  put(env.HOME, ".config/squeal/remote.json", JSON.stringify(settings));
  put(root, "squeal.config.json", JSON.stringify({ nodeTest: [{ name: "app", include: ["t/*.test.mjs"] }], baseline: { onStart: "lookup-only" } }));
  put(root, "package.json", '{"name":"p","private":true,"type":"module"}\n'); put(root, ".gitignore", "node_modules\n");
  put(root, "core.mjs", "export const V = 0;\n");
  for (let i = 0; i < N; i++) put(root, `t/n${String(i).padStart(3, "0")}.test.mjs`,
    `import test from "node:test";\nimport { appendFileSync } from "node:fs";\nimport { V } from "../core.mjs";\ntest("a", async () => { if (process.env.LOST_BED) appendFileSync(process.env.LOST_BED + "/tests.log", Date.now() + " " + process.env.LOST_MACHINE + " ${i} " + V + "\\n"); await new Promise((r) => setTimeout(r, 300)); });\n`);
  const git = (...a) => execFileSync("git", a, { cwd: root, env, stdio: "pipe" });
  git("init", "-q"); git("add", "."); git("-c", "user.name=T", "-c", "user.email=t@example.org", "commit", "-qm", "i");
  return { work, root, machines, env };
}
function cli(b, args, ms = 30000) {
  return new Promise((done) => {
    const t = Date.now(), p = spawn(bin, args, { cwd: b.root, env: b.env, stdio: ["ignore", "pipe", "pipe"] });
    let o = "", e = ""; p.stdout.on("data", (d) => (o += d)); p.stderr.on("data", (d) => (e += d));
    const k = setTimeout(() => p.kill("SIGKILL"), ms);
    p.on("close", (code) => { clearTimeout(k); done({ code, out: o, err: e, ms: Date.now() - t }); });
  });
}
const lines = (p) => (existsSync(p) ? readFileSync(p, "utf8").trim().split("\n").filter(Boolean) : []);
const tests = (b) => lines(join(b.machines, "tests.log")).map((l) => l.split(" "));
/** Every process of the machine ends, and no new connection opens. */
function lose(b, m) {
  writeFileSync(join(b.machines, `${m}.down`), "");
  for (const p of readdirSync("/proc")) if (/^\d+$/.test(p)) try {
    if (readFileSync(`/proc/${p}/environ`, "latin1").split("\0").includes(`HOME=${join(b.machines, m)}`)) process.kill(Number(p), "SIGKILL");
  } catch {}
}
const back = (b, m) => rmSync(join(b.machines, `${m}.down`), { force: true });

/** What `status` says, short. */
async function look(b) {
  const j = await cli(b, ["status", "--json"]); let s = null; try { s = JSON.parse(j.out); } catch {}
  return { s, raw: j };
}
async function until(what, ms, f) { const by = Date.now() + ms; for (;;) { const v = await f(); if (v) return v; if (Date.now() > by) return null; await sleep(what); } }
export { bed, cli, look, until, tests, lose, back, lines, sleep, put, N, kind, scenario, rounds, out, DOWN, LIMIT };
