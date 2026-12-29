// node dock20.mjs <stable|beta> <install> <runner> <files> <trees> <edits> <out.json> [shim dir]: a container project, edits one after another in each worktree (at the same time in two), each to its result and to its telling.
import { execFileSync } from "node:child_process";
import { cpSync, mkdirSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { project, put } from "./project.mjs";
import { now, Side, sleep } from "./side.mjs";

const [name, install, runner, count, trees, edits, out] = process.argv.slice(2), shim = process.env.SHIM && "/home/user/shim";
const uv = join(homedir(), ".local/bin/uv");
// PAUSE: ms after each edit. PLAIN: the project of use.mjs. POLL: ms between two tool calls. HOOKS=all: PreToolUse too.
const pause = Number(process.env.PAUSE ?? 1500), poll = Number(process.env.POLL ?? 50), variant = process.env.VARIANT ? `-${process.env.VARIANT}` : "";
const files = Number(count), work = join(homedir(), "work", `${runner}-${trees}-${name}${shim ? "-t" : ""}${process.env.LOCAL ? "-l" : ""}${variant}`);
// stable is the plugin; every other label is a Rust archive.
mkdirSync(join(work, "one"), { recursive: true });
const first = join(work, "one"), roots = [first, join(work, "two"), join(work, "three")].slice(0, Number(process.env.WT ?? trees));
const extra = { GIT_NO_REPLACE_OBJECTS: "1", DOCKER_LOG: join(work, "docker.log") };
if (shim) extra.PATH = `${shim}:${dirname(process.execPath)}:/usr/local/bin:/usr/bin:/bin`;
const side = new Side(name === "stable" ? "stable" : "beta", install, work, extra), plan = project(runner, files, !process.env.LOCAL);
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
const clock = () => performance.timeOrigin + performance.now();
let db;
function observe(path) {
  const query = db.prepare(`select (select max(number) from revisions) rev,
    (select max(id) from transitions) tx, revision, pending, key is not null keyed
    from test_file_keys where path=?`);
  let prev;
  const seen = [];
  function read() {
    const row = query.get(path);
    const str = JSON.stringify(row);
    if (str !== prev) seen.push({ at: clock(), ...row });
    prev = str;
  }
  read();
  const interval = setInterval(read, 2);
  return () => { clearInterval(interval); read(); return seen; };
}
async function edit(cwd, i, broken) {
  const v = (versions.get(cwd) ?? 0) + 1; versions.set(cwd, v);
  const messages = [];
  const said = (t) => {
    if (t) messages.push([clock(),t]);
    return (broken ? /FAIL/ : /recovered|PASS/).test(t);
  };
  const path = plan.modulePath(i);
  if (process.env.HOOKS === "all") await side.preTool("Edit", path, cwd);
  const finish = shim && observe(runner === "pytest" ? `py/tests/test_m${i}.py` : `test/m${i}.test.js`);
  const at = clock(), began = now();
  put(cwd, path, plan.moduleText(i, broken, v));
  let told = said(await side.toolCall("Edit", path, cwd)) ? now() - began : null;
  while (told === null && now() - began < 60000) { await sleep(poll); if (said(await side.toolCall("Read", path, cwd))) told = now() - began; }
  const closed = clock(), observed = finish?.();
  let again = 0; if (pause) for (let n = 0; n < 2; n++) if (said(await side.toolCall("Read", path, cwd))) again++;
  rec.edits.push({ root: roots.indexOf(cwd), i, broken, at, told, again, closed, observed, messages });
}
try {
  for (const r of roots) { await side.start(r); await side.squeal(["start"], { cwd: r }); }
  const began = now();
  for (const r of roots) { const a = await side.squeal(["run", "--all", "--wait", "300000"], { cwd: r, ms: 330000 }); rec.all = [...(rec.all ?? []), a.ms, a.code, a.text.slice(0, 160)]; }
  rec.ready = []; for (const r of roots) rec.ready.push(await until(r, 120000)); rec.first = now() - began; await sleep(3000);
  rec.epoch = clock() - Number(process.hrtime.bigint()) / 1e6;
  if (shim) db = new DatabaseSync(join(first, ".git/squeal/store.sqlite"), {readOnly: true});
  await Promise.all(roots.map(async (r) => { for (let n = 0; n < Number(process.env.EDITS ?? edits); n++) { await edit(r, 5 + (n >> 1), n % 2 === 0); await sleep(pause); } }));
  db?.close();
  rec.epochEnd = clock() - Number(process.hrtime.bigint()) / 1e6;
} catch (e) { rec.error = String(e.stack).slice(0, 900); }
for (const r of roots) await side.squeal(["stop"], { cwd: r }).catch(() => {});
rec.hooks = side.hooks; writeFileSync(out, JSON.stringify(rec));
const q = (l, p) => [...l].sort((a, b) => a - b)[Math.min(l.length - 1, Math.floor(l.length * p))];
const t = rec.edits.map((e) => e.told ?? 60000), br = rec.edits.filter((e) => e.broken).map((e) => e.told ?? 60000), fx = rec.edits.filter((e) => !e.broken).map((e) => e.told ?? 60000);
console.log(name, runner + variant, `${roots.length} tree`, "n", t.length, "min", Math.min(...t), "p50", q(t, .5), "p90", q(t, .9), "max", Math.max(...t), "| fail p50", q(br, .5), "fix p50", q(fx, .5), "| not told", rec.edits.filter((e) => e.told === null).length, "twice", rec.edits.filter((e) => e.again).length, "| first", rec.first, JSON.stringify(rec.all), JSON.stringify(rec.ready), rec.error ?? "");
if (rec.error || rec.all[1] !== 0 || rec.ready[0].passing !== files || rec.edits.length !== +edits || rec.edits.some(e => !e.told || e.again) || rec.hooks.some(h => h.code)) process.exitCode = 1;
