// Row 032-1082, throwaway: further worktrees of a real project, beta.242 (old) beside the new head.
// node real.mjs <alone|edit|five> <builds dir> <project> <install file> <out> <rounds>
import { spawn, spawnSync } from "node:child_process";
import { appendFileSync, mkdirSync, readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { idOf, visibility } from "../../bench/evidence.mjs";
const [kind, builds, project, installFile, out, n] = process.argv.slice(2);
const install = readFileSync(installFile, "utf8").trim();
const now = () => performance.now(), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
mkdirSync(out, { recursive: true });
const say = (row) => { appendFileSync(join(out, "rows.jsonl"), JSON.stringify(row) + "\n"); console.log(JSON.stringify(row)); };
const run = (s, cmd, args, cwd, may = false) => { const r = spawnSync(cmd, args, { cwd, env: s.env, encoding: "utf8", maxBuffer: 1 << 28 }); if (r.status !== 0 && !may) throw Error(`${cmd} ${args.join(" ")}: ${r.status} ${r.stdout?.slice(-1500)} ${r.stderr?.slice(-1500)}`); return r; };
const go = (s, args, cwd) => new Promise((ok) => { const c = spawn(s.bin, args, { cwd, env: s.env, stdio: ["ignore", "pipe", "pipe"] }); let text = ""; c.stdout.on("data", (d) => (text += d)); c.stderr.on("data", (d) => (text += d)); c.on("exit", (code) => ok({ code, text })); });
const stat = () => { const f = readFileSync("/proc/stat", "utf8").split("\n")[0].trim().split(/\s+/).slice(1).map(Number); return { busy: (f[0] + f[1] + f[2] + f[5] + f[6]) / 100, idle: f[3] + f[4], all: f.slice(0, 8).reduce((a, b) => a + b, 0) }; };
async function quiet() { for (let calm = 0, i = 0; calm < 3 && i < 240; i++) { const a = stat(); await sleep(1000); const b = stat(); calm = 1 - (b.idle - a.idle) / (b.all - a.all) < 0.08 ? calm + 1 : 0; } }
const log = (s, root) => { try { return readFileSync(join(s.store, "logs", `daemon-${idOf(root)}.log`), "utf8").split("\n").filter((l) => /walk/.test(l)); } catch { return []; } };
const has = (s, root, text) => log(s, root).some((l) => l.includes(text));
const keyed = (s, root) => { try { return visibility(s.store, [root])[0].inventory; } catch { return 0; } };
async function until(f, seconds, what) { const end = now() + seconds * 1000; while (!f()) { if (now() > end) throw Error(`not in time: ${what}`); await sleep(100); } }
async function side(name) {
  const work = join("/tmp/rw", name), dir = join(builds, name);
  const plugin = join(dir, "plugin");
  const env = { HOME: join(work, "home"), PATH: process.env.PATH, XDG_RUNTIME_DIR: join(work, "run"), XDG_CACHE_HOME: join(work, "cache"), TMPDIR: join(work, "tmp"), GIT_NO_REPLACE_OBJECTS: "1", };
  if (name !== "stable") env.SQUEAL_RUNNER_HOST = join(plugin, "dist/cli/squeal.mjs");
  for (const d of [env.HOME, env.XDG_RUNTIME_DIR, env.XDG_CACHE_HOME, env.TMPDIR]) mkdirSync(d, { recursive: true, mode: 0o700 });
  const s = { name, work, env, bin: name === "stable" ? join(plugin, "bin/squeal") : join(dir, "squeal"), roots: [join(work, "wt0")] };
  s.store = join(s.roots[0], ".git/squeal");
  run(s, "cp", ["-a", project, s.roots[0]], work);
  const t = now(), a = stat();
  run(s, s.bin, ["start"], s.roots[0]);
  await until(() => keyed(s, s.roots[0]) > 0, 600, "the first worktree");
  const keys = now() - t;
  await quiet();
  if (name === "new") await until(() => has(s, s.roots[0], "stored for other worktrees"), 300, "stored");
  s.files = keyed(s, s.roots[0]);
  say({ kind, side: name, what: "first worktree", files: s.files, keys: Math.round(keys), cpu: +(stat().busy - a.busy).toFixed(1), log: log(s, s.roots[0]) });
  return s;
}
function tree(s) { const root = join(s.work, `wt${s.roots.length}`); run(s, "git", ["worktree", "add", "-q", "-b", `wt${s.roots.length}`, root], s.roots[0]); run(s, "sh", ["-c", install], root); s.roots.push(root); return root; }
const confirmed = (s, root) => s.name !== "new" || has(s, root, "all confirmed here") || (log(s, root).some((l) => / 0 taken over/.test(l)) && !log(s, root).some((l) => / [1-9]\d* taken over/.test(l)));
// Listings so far, of every daemon (the builds here write a byte for each).
const marks = () => { try { return readdirSync("/tmp/join-marks").reduce((n, f) => n + statSync(join("/tmp/join-marks", f)).size, 0); } catch { return 0; } };
const sides = [];
for (const x of ["old", "new", ...(kind === "stable" ? ["stable"] : [])]) sides.push(await side(x));
if (kind.startsWith("window")) {
  // The same three minutes for both, with the first worktree there ("window") or stopped ("window-only").
  for (let i = 0; i < Number(n); i++) for (const s of i % 2 ? [...sides].reverse() : sides) {
    for (const o of sides) run(o, o.bin, ["stop"], o.roots[0], true);
    if (kind === "window") { run(s, s.bin, ["start"], s.roots[0]); await sleep(5000); await quiet(); }
    const root = tree(s); await quiet();
    const a = stat(), m = marks(), t = now(), parts = [];
    const r = await go(s, ["start"], root);
    for (let k = 1; k <= 18; k++) { await sleep(Math.max(0, t + k * 10000 - now())); parts.push(Math.round(stat().busy - a.busy)); }
    say({ kind, side: s.name, round: i, code: r.code, cpu: parts.at(-1), each10s: parts, listings: marks() - m, log: log(s, root), first: log(s, s.roots[0]) });
    run(s, s.bin, ["stop"], root, true);
  }
  for (const s of sides) run(s, s.bin, ["stop"], s.roots[0], true);
  process.exit(0);
}
// Small tests that import a source of the project, spread over the list.
const tests = run(sides[0], "git", ["ls-files", "-s", "--", "*.test.ts"], sides[0].roots[0]).stdout.trim().split("\n").map((l) => l.split("\t")[1])
  .filter((f) => { if (/fixture|^docs\//.test(f)) return false; const t = readFileSync(join(sides[0].roots[0], f), "utf8"); return t.length < 6000 && /from ["']\.\.?\//.test(t) && !/spawn|exec|daemon|fetch|timeout/i.test(t); });
const picked = Array.from({ length: 6 }, (_, i) => tests[Math.floor((i + 0.5) * tests.length / 6)]);
if (kind === "edit") say({ kind, what: "edited", of: tests.length, picked });
for (let i = 0; i < Number(n); i++) for (const s of i % 2 ? [...sides].reverse() : sides) {
  // Alone means alone: the first worktrees rest.
  if (kind === "stable" || kind === "edit") for (const o of sides) run(o, o.bin, ["stop"], o.roots[0], true);
  const roots = Array.from({ length: kind === "five" ? 5 : 1 }, () => tree(s));
  await quiet();
  const a = stat(), t = now(), r = await Promise.all(roots.map((root) => go(s, ["start"], root)));
  const at = roots.map(() => ({}));
  const look = () => { for (const [k, root] of roots.entries()) { if (!at[k].keys && keyed(s, root) >= s.files) at[k].keys = Math.round(now() - t); if (at[k].keys && !at[k].sure && confirmed(s, root)) at[k].sure = Math.round(now() - t); } };
  const row = { kind, side: s.name, round: i, codes: r.map((x) => x.code), text: r.find((x) => x.code)?.text.slice(-500) };
  if (kind === "edit") {
    await until(() => (look(), at[0].keys), 600, "keys");
    row.edits = [];
    for (const [k, file] of picked.entries()) {
      await sleep(500);
      const open = !confirmed(s, roots[0]), t1 = now();
      appendFileSync(join(roots[0], file), `\n// edit ${k}\n`);
      const w = await go(s, ["status", "--wait", "90000", file], roots[0]);
      row.edits.push({ ms: Math.round(now() - t1), open, code: w.code, text: w.text.slice(0, 160) });
    }
  }
  await until(() => (look(), at.every((x) => x.sure)), 900, "all confirmed");
  await quiet();
  if (kind === "edit") {
    // The same edits again, with nothing left to do beside them.
    row.after = [];
    for (const [k, file] of picked.entries()) {
      await sleep(500);
      const t1 = now(); appendFileSync(join(roots[0], file), `\n// again ${k}\n`);
      const w = await go(s, ["status", "--wait", "90000", file], roots[0]);
      row.after.push({ ms: Math.round(now() - t1), code: w.code });
    }
  }
  say({ ...row, at, cpu: +(stat().busy - a.busy).toFixed(1), log: roots.map((root) => log(s, root)) });
  for (const root of roots) run(s, s.bin, ["stop"], root, true);
}
for (const s of sides) run(s, s.bin, ["stop"], s.roots[0], true);
// merged line
// loose ends
