// node dock20.mjs <stable|beta> <install> <runner> <files> <trees> <edits> <out.json> [shim dir]: a container project, edits one after another in each worktree (at the same time in two), each to its result and to its telling.
import { execFileSync } from "node:child_process";
import { cpSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { plain } from "./plain.mjs";
import { project, put } from "./project.mjs";
import { now, Side, sleep } from "./side.mjs";
import { cost, sample } from "./wakes.mjs";
const [name, install, runner, count, trees, edits, out, shim] = process.argv.slice(2);
const uv = join(homedir(), ".local/bin/uv");
// PAUSE: ms after each edit. PLAIN: the project of use.mjs. POLL: ms between two tool calls. HOOKS=all: PreToolUse too.
const pause = Number(process.env.PAUSE ?? 1500), poll = Number(process.env.POLL ?? 50), variant = process.env.VARIANT ? `-${process.env.VARIANT}` : "";
const files = Number(count), work = join(homedir(), "work", `${runner}-${trees}-${name}${shim ? "-t" : ""}${process.env.LOCAL ? "-l" : ""}${variant}`);
// stable is the plugin; every other label is a Rust archive.
rmSync(work, { recursive: true, force: true }); mkdirSync(join(work, "one"), { recursive: true });
const first = join(work, "one"), roots = [first, join(work, "two"), join(work, "three")].slice(0, Number(process.env.WT ?? trees));
const extra = { DOCKER_LOG: join(work, "docker.log") };
if (shim) extra.PATH = `${shim}:${dirname(process.execPath)}:/usr/local/bin:/usr/bin:/bin`;
const side = new Side(name === "stable" ? "stable" : "beta", install, work, extra), plan = process.env.PLAIN ? plain(runner, files) : project(runner, files, !process.env.LOCAL);
const git = (cwd, ...a) => execFileSync("git", a, { cwd, env: side.env, stdio: "pipe" });
const rec = { side: name, runner, trees: roots.length, files, edits: [] };
plan.write(first); git(first, "init", "-qb", "main"); git(first, "remote", "add", "origin", plan.origin); git(first, "add", "-A"); git(first, "commit", "-qm", "p");
for (const r of roots.slice(1)) git(first, "worktree", "add", "-qb", r.split("/").at(-1), r);
if (process.env.LOCAL && runner === "pytest") for (const r of roots) { execFileSync(uv, ["venv", "-q", "--python", "3.13", join(r, "py/.venv")]); execFileSync(uv, ["pip", "install", "-q", "--python", join(r, "py/.venv/bin/python"), "pytest==9.2.0"]); }
if (runner === "jest" || runner === "vitest") for (const r of roots) cpSync(join(homedir(), `deps/${runner}/node_modules`), join(r, "node_modules"), { recursive: true, verbatimSymlinks: true });
put(join(side.env.HOME, ".config/squeal"), "containers.json", JSON.stringify({ allow: { [plan.origin]: { enabled: true, targets: ["api"] } } }));
async function until(cwd, ms) {
  const end = now() + ms; let c;
  while (now() < end) { c = await side.counts(cwd); if (c && c.passing === files && c.failing === 0) return c; await sleep(300); }
  return { late: true, ...c };
}
const versions = new Map();
async function edit(cwd, i, broken) {
  const v = (versions.get(cwd) ?? 0) + 1; versions.set(cwd, v);
  const said = (t) => (broken ? /FAIL/ : /recovered|PASS/).test(t);
  const path = plan.modulePath(i);
  if (process.env.HOOKS === "all") await side.preTool("Edit", path, cwd);
  const at = Date.now(), began = now();
  put(cwd, path, plan.moduleText(i, broken, v));
  let told = said(await side.toolCall("Edit", path, cwd)) ? now() - began : null;
  while (told === null && now() - began < 60000) { await sleep(poll); if (said(await side.toolCall("Read", path, cwd))) told = now() - began; }
  let again = 0; if (pause) for (let n = 0; n < 2; n++) if (said(await side.toolCall("Read", path, cwd))) again++;
  rec.edits.push({ root: roots.indexOf(cwd), i, broken, at, told, again });
}
try {
  for (const r of roots) { await side.start(r); await side.squeal(["start"], { cwd: r }); }
  const began = now();
  for (const r of roots) { const a = await side.squeal(["run", "--all", "--wait", "300000"], { cwd: r, ms: 330000 }); rec.all = [...(rec.all ?? []), a.ms, a.code, a.text.slice(0, 160)]; }
  rec.ready = []; for (const r of roots) rec.ready.push(await until(r, 120000)); rec.first = now() - began; await sleep(3000);
  const before = process.env.WAKES && sample(work);
  await Promise.all(roots.map(async (r) => { for (let n = 0; n < Number(process.env.EDITS ?? edits); n++) { await edit(r, 5 + (n >> 1), n % 2 === 0); await sleep(pause); } }));
  if (before) { rec.wakes = { edits: cost(before, sample(work)) }; await sleep(5000); const rest = sample(work); await sleep(60000); rec.wakes.idle = cost(rest, sample(work)); console.log(name, variant, "WAKES", JSON.stringify(rec.wakes)); }
  rec.ps = execFileSync("sh", ["-c", "ps -eo pid,ppid,rss,etimes,args | grep -E 'runner-host|docker exec|squeal' | grep -v 'grep\\|dock20'"]).toString().split("\n").map((l) => l.slice(0, 260));
} catch (e) { rec.error = String(e.stack).slice(0, 900); }
for (const r of roots) await side.squeal(["stop"], { cwd: r }).catch(() => {});
writeFileSync(out, JSON.stringify(rec, null, 1));
const q = (l, p) => [...l].sort((a, b) => a - b)[Math.min(l.length - 1, Math.floor(l.length * p))];
const t = rec.edits.map((e) => e.told ?? 60000), br = rec.edits.filter((e) => e.broken).map((e) => e.told ?? 60000), fx = rec.edits.filter((e) => !e.broken).map((e) => e.told ?? 60000);
console.log(name, runner + variant, `${roots.length} tree`, "n", t.length, "min", Math.min(...t), "p50", q(t, .5), "p90", q(t, .9), "max", Math.max(...t), "| fail p50", q(br, .5), "fix p50", q(fx, .5), "| not told", rec.edits.filter((e) => e.told === null).length, "twice", rec.edits.filter((e) => e.again).length, "| first", rec.first, JSON.stringify(rec.all), JSON.stringify(rec.ready), rec.error ?? "");
