// Row 032-1082, throwaway: when does a further worktree get its first result, and all of them?
// node probe.mjs <case> <joins> <beta dir> <stable dir> <template> <out>
import { spawn, spawnSync } from "node:child_process";
import { appendFileSync, cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { visibility } from "../../bench/evidence.mjs";

const [kind, n, beta, stable, template, out] = process.argv.slice(2);
const joins = Number(n);
const base = "/tmp/jp";
const MARKS = "/tmp/join-marks";
const now = () => performance.timeOrigin + performance.now();
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
rmSync(MARKS, { recursive: true, force: true });
for (const d of [out, MARKS, base]) mkdirSync(d, { recursive: true });
const FILES = Number(process.env.FILES);
const rows = [];
const say = (row) => { rows.push(row); appendFileSync(join(out, "rows.jsonl"), JSON.stringify(row) + "\n"); console.log(JSON.stringify(row)); };

function side(name, tag) {
  const work = join(base, `${name}-${tag}`);
  const dir = name === "beta" ? beta : stable;
  const plugin = join(dir, "plugin");
  const env = { HOME: join(work, "home"), PATH: `${dirname(process.execPath)}:/usr/local/bin:/usr/bin:/bin`,
    XDG_RUNTIME_DIR: join(work, "run"), XDG_CACHE_HOME: join(work, "cache"), TMPDIR: join(work, "tmp"), GIT_NO_REPLACE_OBJECTS: "1" };
  for (const d of [env.HOME, env.XDG_RUNTIME_DIR, env.XDG_CACHE_HOME, env.TMPDIR]) mkdirSync(d, { recursive: true });
  if (name === "beta") env.SQUEAL_RUNNER_HOST = join(plugin, "dist/cli/squeal.mjs");
  const bin = name === "beta" ? join(dir, "squeal") : join(plugin, "bin/squeal");
  const roots = [join(work, "wt0")];
  run("cp", ["-a", template, roots[0]], work, env);
  const s = { name, work, env, bin, roots, store: join(roots[0], ".git/squeal") };
  return s;
}
function run(cmd, args, cwd, env, may = false) {
  const r = spawnSync(cmd, args, { cwd, env, encoding: "utf8", maxBuffer: 1 << 28 });
  if (r.status !== 0 && !may) throw Error(`${cmd} ${args.join(" ")}: ${r.status} ${r.error ?? ""} ${r.stdout?.slice(-1500)} ${r.stderr?.slice(-1500)}`);
  return r;
}
const go = (cmd, args, cwd, env) => new Promise((ok) => {
  const c = spawn(cmd, args, { cwd, env, stdio: ["ignore", "pipe", "pipe"] });
  let text = ""; c.stdout.on("data", (d) => (text += d)); c.stderr.on("data", (d) => (text += d));
  c.on("exit", (code) => ok({ code, text, at: now() }));
});
function addTree(s) {
  const i = s.roots.length, root = join(s.work, `wt${i}`);
  run("git", ["worktree", "add", "-q", "-b", `wt${i}`, root], s.roots[0], s.env);
  run("cp", ["-a", join(s.roots[0], "node_modules"), join(root, "node_modules")], s.work, s.env);
  s.roots.push(root);
  return root;
}
const stat = () => { const f = readFileSync("/proc/stat", "utf8").split("\n")[0].trim().split(/\s+/).slice(1).map(Number); return { idle: f[3] + f[4], steal: f[7], all: f.slice(0, 8).reduce((a, b) => a + b, 0) }; };
async function quiet() {
  for (let calm = 0, i = 0; calm < 3 && i < 120; i++) { const a = stat(); await sleep(1000); const b = stat(); calm = 1 - (b.idle - a.idle) / (b.all - a.all) < 0.08 ? calm + 1 : 0; }
}
/** Starts these worktrees one after the other, as the benchmark does, and watches the store. */
async function measure(s, roots, what, limit = 240000) {
  const t = roots.map(() => ({}));
  const load = stat();
  let more = true;
  const poll = (async () => {
    while (more) {
      const before = now();
      try {
        for (const [i, r] of visibility(s.store, roots).entries()) {
          if (r.inventory) t[i].keys ??= now();
          if (r.current) { t[i].first ??= now(); t[i].firstCount ??= r.current; }
          if (r.current === FILES) t[i].all ??= now();
          t[i].last = r.current;
        }
      } catch (e) { t.error = String(e); }
      if (t.every((x) => x.all) || before > (t.end ?? Infinity)) break;
      await sleep(100);
    }
  })();
  for (const [i, root] of roots.entries()) {
    t[i].spawn = now();
    const r = await go(s.bin, ["start"], root, s.env);
    t[i].started = r.at; t[i].code = r.code; if (r.code) t[i].text = r.text.slice(-800);
  }
  t.end = now() + limit;
  await poll; more = false;
  const end = stat();
  for (const [i, x] of t.entries()) {
    const d = (k) => (x[k] ? Math.round(x[k] - x.spawn) : null);
    say({ kind, side: s.name, what, wt: roots[i].split("/").pop(), root: roots[i], id: idOf(roots[i]), spawn: x.spawn, code: x.code, text: x.text,
      started: d("started"), keys: d("keys"), first: d("first"), firstCount: x.firstCount, all: d("all"), last: x.last, error: t.error,
      busy: +(1 - (end.idle - load.idle) / (end.all - load.all)).toFixed(2), steal: +((end.steal - load.steal) / (end.all - load.all)).toFixed(3) });
  }
}
import { idOf } from "../../bench/evidence.mjs";
const stop = (s, root) => run(s.bin, ["stop"], root, s.env, true);
async function ready(tag) {
  const both = ["beta", "stable"].map((x) => side(x, tag));
  for (const s of both) {
    run(s.bin, ["start"], s.roots[0], s.env);
    run(s.bin, ["run", "--all", "--wait", "600000"], s.roots[0], s.env);
  }
  await quiet();
  return both;
}
const order = (i, pair) => (i % 2 ? [...pair].reverse() : pair);
function busyWork(count) {
  const kids = [];
  let on = true;
  for (let k = 0; k < count; k++) {
    const dir = join(base, `other${k}`);
    if (!existsSync(dir)) run("cp", ["-a", template, dir], base, process.env);
    const again = () => { if (!on) return; const c = spawn(join(dir, "node_modules/.bin/vitest"), ["run"], { cwd: dir, stdio: "ignore", detached: true }); kids[k] = c; c.on("exit", again); };
    again();
  }
  return () => { on = false; for (const c of kids) try { process.kill(-c.pid, "SIGKILL"); } catch {} };
}
if (kind === "quiet" || kind === "busy") {
  const both = await ready("a");
  const end = kind === "busy" ? busyWork(2) : () => {};
  if (kind === "busy") await sleep(8000);
  for (let i = 0; i < joins; i++) for (const s of order(i, both)) {
    const root = addTree(s);
    if (kind === "quiet") await quiet();
    await measure(s, [root], `join ${i}`);
    stop(s, root);
  }
  end();
  for (const s of both) stop(s, s.roots[0]);
} else if (kind === "together") {
  // The benchmark's six worktrees: five joins at once, with a busy loop for each processor.
  const both = await ready("a");
  for (let i = 0; i < joins; i++) for (const s of order(i, both)) {
    const roots = [0, 1, 2, 3, 4].map(() => addTree(s));
    await quiet();
    const load = spawn(process.execPath, [new URL("../../bench/load.mjs", import.meta.url).pathname, "100"], { stdio: "ignore" });
    await sleep(3000);
    await measure(s, roots, `five at once ${i}`);
    load.kill("SIGTERM");
    for (const r of roots) stop(s, r);
  }
  for (const s of both) stop(s, s.roots[0]);
} else if (kind === "firstpass") {
  for (let i = 0; i < joins; i++) for (const name of order(i, ["beta", "stable"])) {
    const s = side(name, `p${i}`);
    const root = addTree(s);
    await quiet();
    run(s.bin, ["start"], s.roots[0], s.env);
    const pass = go(s.bin, ["run", "--all", "--wait", "600000"], s.roots[0], s.env);
    // The first worktree has some results, and is far from done.
    for (;;) { try { if (visibility(s.store, [s.roots[0]])[0].current >= 60) break; } catch {} await sleep(200); }
    await measure(s, [root], `during the first pass ${i}`);
    await pass;
    for (const r of s.roots) stop(s, r);
  }
} else throw Error(kind);
for (const f of ["rust.jsonl", "ts.jsonl"]) if (existsSync(join(MARKS, f))) cpSync(join(MARKS, f), join(out, f));
writeFileSync(join(out, "done"), String(rows.length));
