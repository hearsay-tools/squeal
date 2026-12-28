// Row 032-1082, throwaway: when does a further worktree get its first result, and all of them?
// node probe.mjs <case> <joins> <beta dir> <stable dir> <template> <out>
import { spawn, spawnSync } from "node:child_process";
import { appendFileSync, cpSync, existsSync, mkdirSync, readFileSync, readdirSync, readlinkSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { visibility } from "../../bench/evidence.mjs";

const [kind, n, builds, part, template, out] = process.argv.slice(2);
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
  const dir = join(builds, name);
  const plugin = join(dir, "plugin");
  const env = { HOME: join(work, "home"), PATH: `${dirname(process.execPath)}:/usr/local/bin:/usr/bin:/bin`,
    XDG_RUNTIME_DIR: join(work, "run"), XDG_CACHE_HOME: join(work, "cache"), TMPDIR: join(work, "tmp"), GIT_NO_REPLACE_OBJECTS: "1" };
  for (const d of [env.HOME, env.XDG_RUNTIME_DIR, env.XDG_CACHE_HOME, env.TMPDIR]) mkdirSync(d, { recursive: true });
  if (name !== "stable") env.SQUEAL_RUNNER_HOST = join(plugin, "dist/cli/squeal.mjs");
  const bin = name !== "stable" ? join(dir, "squeal") : join(plugin, "bin/squeal");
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
  run("cp", [kind === "crowd" ? "-al" : "-a", join(s.roots[0], "node_modules"), join(root, "node_modules")], s.work, s.env);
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
  for (let i = 0; i < joins; i++) for (const name of order(i + Number(part), ["old", "new", "stable"])) {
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
} else if (kind === "crowd") {
  // 30 joined worktrees. What do they cost while nothing is stored, while the first one goes on, and at rest?
  const TREES = 30;
  // Each process of this side by name; the daemon is the one that is no node. CPU in ns from schedstat.
  const cpu = (s) => { let ns = 0, rss = 0, hosts = 0; const names = {}; for (const p of readdirSync("/proc")) if (/^\d+$/.test(p)) try {
    if (!readFileSync(`/proc/${p}/environ`, "utf8").includes(`HOME=${s.env.HOME}\0`)) continue;
    const exe = readlinkSync(`/proc/${p}/exe`).split("/").pop(); names[exe] = (names[exe] ?? 0) + 1;
    if (exe.startsWith("node")) { hosts++; continue; }
    for (const t of readdirSync(`/proc/${p}/task`)) ns += Number(readFileSync(`/proc/${p}/task/${t}/schedstat`, "utf8").split(" ")[0]);
    rss += Number(readFileSync(`/proc/${p}/stat`, "utf8").split(") ")[1].split(" ")[21]) * 4096;
  } catch {} return { s: ns / 1e9, rss, others: hosts, names }; };
  for (const name of order(Number(part), ["old", "new"])) {
    const s = side(name, `c`);
    const roots = Array.from({ length: TREES }, () => addTree(s));
    const seen = () => visibility(s.store, roots);
    const files = run("git", ["ls-files"], s.roots[0], s.env).stdout.split("\n").filter((f) => /\.test\.[mc]?[jt]sx?$/.test(f));
    if (files.length !== FILES) throw Error(`${files.length} test files`);
    // The first worktree has other text in 300 of them, so 200 results count for the others.
    const other = files.slice(200).map((f) => join(s.roots[0], f));
    for (const f of other) appendFileSync(f, "\n// other\n");
    run(s.bin, ["start"], s.roots[0], s.env);
    await go(s.bin, ["run", "--all", "--wait", "600000"], s.roots[0], s.env);
    for (const r of roots) run(s.bin, ["start"], r, s.env);
    const end = now() + 180000;
    while (!seen().every((r) => r.current >= 200)) { if (now() > end) throw Error(`join: ${JSON.stringify(seen())}`); await sleep(500); }
    await sleep(5000);
    const span = async (what, work) => { const a = cpu(s), t = now(); const extra = await work(); const b = cpu(s);
      say({ kind, side: name, part, what, seconds: +((now() - t) / 1000).toFixed(1), daemonCpu: +(b.s - a.s).toFixed(4), names: b.names, share: +((b.s - a.s) / ((now() - t) / 1000)).toFixed(5), rss: b.rss, others: b.others, ...extra }); };
    await span("nothing stored", () => sleep(60000));
    await span("the first worktree stores 300 of a third content", async () => {
      for (const f of other) appendFileSync(f, "// third\n");
      const r = await go(s.bin, ["run", "--all", "--wait", "600000"], s.roots[0], s.env); await sleep(12000);
      return { code: r.code, current: seen().map((x) => x.current) };
    });
    await span("the first worktree runs the other 300", async () => {
      run("git", ["checkout", "-q", "--", "."], s.roots[0], s.env);
      const r = await go(s.bin, ["run", "--all", "--wait", "600000"], s.roots[0], s.env);
      const at = now(); let all = null;
      while (now() - at < 40000) { if (all === null && seen().every((x) => x.current === FILES)) all = Math.round(now() - r.at); await sleep(500); }
      return { code: r.code, allAfterRun: all, current: seen().map((x) => x.current) };
    });
    const rest = now();
    while (cpu(s).others > 12 && now() - rest < 200000) await sleep(2000);
    await span("at rest, nothing stored", () => sleep(60000));
    await span("at rest, the first one runs all again", async () => { const r = await go(s.bin, ["run", "--all", "--force", "--wait", "600000"], s.roots[0], s.env); await sleep(15000); return { code: r.code, tail: r.text.slice(-300) }; });
    for (const r of s.roots) stop(s, r);
  }
} else if (kind === "restart" || kind === "edit") {
  // Joined at 200 of 500; the first one stores the other 300. Then the daemon is killed before they are taken
  // over, or a joined worktree breaks 5 of these tests in that moment.
  const { DatabaseSync } = await import("node:sqlite");
  const pids = (s) => readdirSync("/proc").filter((p) => { try { return /^\d+$/.test(p) && readFileSync(`/proc/${p}/environ`, "utf8").includes(`HOME=${s.env.HOME}\0`) && !readlinkSync(`/proc/${p}/exe`).split("/").pop().startsWith("node"); } catch { return false; } });
  for (let i = 0; i < joins; i++) for (const name of order(i, ["old", "new"])) {
    const s = side(name, `${kind}${i}`);
    const roots = [0, 1, 2].map(() => addTree(s));
    const files = run("git", ["ls-files"], s.roots[0], s.env).stdout.split("\n").filter((f) => /\.test\.[mc]?[jt]sx?$/.test(f));
    for (const f of files.slice(200)) appendFileSync(join(s.roots[0], f), "\n// other\n");
    run(s.bin, ["start"], s.roots[0], s.env);
    await go(s.bin, ["run", "--all", "--wait", "600000"], s.roots[0], s.env);
    for (const r of roots) run(s.bin, ["start"], r, s.env);
    const seen = () => visibility(s.store, roots).map((x) => x.current);
    const until = async (f, ms) => { const end = now() + ms; while (now() < end) { try { if (f()) return true; } catch {} await sleep(50); } return false; };
    if (!(await until(() => seen().every((c) => c >= 200), 180000))) throw Error(`join ${seen()}`);
    await sleep(11000);
    run("git", ["checkout", "-q", "--", "."], s.roots[0], s.env);
    const pass = go(s.bin, ["run", "--all", "--wait", "600000"], s.roots[0], s.env);
    await until(() => visibility(s.store, [s.roots[0]])[0].current >= FILES - 5, 300000);
    const before = seen(), at = now();
    const broken = files.slice(-5);
    if (kind === "restart") {
      for (const p of pids(s)) process.kill(Number(p), "SIGKILL");
      await pass;
      for (const r of [...roots, s.roots[0]]) run(s.bin, ["start"], r, s.env, true);
    } else for (const f of broken) appendFileSync(join(roots[0], f), "\nimport { it as now } from \"vitest\";\nnow(\"is broken here\", () => { throw Error(\"broken\"); });\n");
    const want = kind === "edit" ? [FILES - 5, FILES, FILES] : [FILES, FILES, FILES];
    // An old pass that counts for a broken test, at any time from two seconds after the edit on.
    let wrong = 0;
    const bad = () => { const db = new DatabaseSync(join(s.store, "store.sqlite"), { readOnly: true }); try { return db.prepare(`SELECT count(*) n FROM known_states s JOIN checks c ON c.id=s.check_id WHERE s.worktree_id=? AND s.validity='current' AND c.kind='file' AND c.test_path IN (${broken.map(() => "?")}) AND NOT EXISTS (SELECT 1 FROM known_states x JOIN checks d ON d.id=x.check_id WHERE x.worktree_id=s.worktree_id AND d.test_path=c.test_path AND x.outcome='fail')`).get(idOf(roots[0]), ...broken).n; } finally { db.close(); } };
    const all = await until(() => { if (kind === "edit" && now() - at > 2000) wrong = Math.max(wrong, bad()); return JSON.stringify(seen()) === JSON.stringify(want); }, 60000);
    await sleep(3000);
    const status = kind === "edit" ? run(s.bin, ["status", "--wait", "60000", ...broken], roots[0], s.env, true) : null;
    const db = new DatabaseSync(join(s.store, "store.sqlite"), { readOnly: true });
    const runs = roots.map((r) => db.prepare("SELECT count(*) n FROM runs WHERE worktree_id=?").get(idOf(r)).n); db.close();
    say({ kind, side: name, part, round: i, before, after: seen(), all: all ? Math.round(now() - at - 3000) : null, wrong, ends: kind === "edit" ? bad() : null, status: status?.status, runs });
    if (kind === "edit") await pass;
    for (const r of s.roots) stop(s, r);
  }
} else throw Error(kind);
for (const f of ["rust.jsonl", "ts.jsonl"]) if (existsSync(join(MARKS, f))) cpSync(join(MARKS, f), join(out, f));
writeFileSync(join(out, "done"), String(rows.length));
