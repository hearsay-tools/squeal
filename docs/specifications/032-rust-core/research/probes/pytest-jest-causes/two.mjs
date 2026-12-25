// Two worktrees at one commit. node two.mjs <stable|beta> <install> <runner> <files> <out> [docker]
// First worktree runs all, second starts; counts and stored keys are read 25 s later or once all pass.
import { execFileSync } from "node:child_process";
import { cpSync, mkdirSync, rmSync, writeFileSync, readdirSync, statSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { project, put } from "./project.mjs";
import { now, Side, sleep } from "./side.mjs";
const [name, install, runner, count, out, docker] = process.argv.slice(2);
const files = Number(process.env.FILES ?? count);
const deps = join(homedir(), "deps");
const work = join(homedir(), "work", out.replace(/[^a-z0-9-]/gi, "_"));
const first = join(work, "one"), second = join(work, "two");
rmSync(work, { recursive: true, force: true }); mkdirSync(first, { recursive: true });
const side = new Side(name, install, work);
const plan = project(runner, files, Boolean(docker));
const git = (cwd, ...a) => execFileSync("git", a, { cwd, env: side.env, stdio: "pipe" });
function deps1(cwd) {
  if (docker) return;
  if (runner === "jest" || runner === "vitest")
    cpSync(join(deps, runner, "node_modules"), join(cwd, "node_modules"), { recursive: true, verbatimSymlinks: true });
  if (runner === "pytest") {
    const uv = join(homedir(), ".local/bin/uv"), py = join(cwd, "py/.venv/bin/python");
    execFileSync(uv, ["venv", "-q", "--python", "3.13", join(cwd, "py/.venv")]);
    execFileSync(uv, ["pip", "install", "-q", "--python", py, "pytest==9.2.0"]);
  }
}
plan.write(first);
if (process.env.TWEAK === "dynamic" && runner === "pytest")
  for (let i = 0; i < files; i += 2)
    put(first, `py/tests/test_m${i}.py`, `import importlib\n\nN = ${i}\nf = importlib.import_module(f"app.m{N}").f\n\n\ndef test_a():\n    assert f(1) == ${i + 2}\n`);
else if (process.env.TWEAK === "dynamic" && runner === "vitest")
  for (let i = 0; i < files; i += 2)
    put(first, `test/m${i}.test.js`, `import { expect, test } from "vitest";\nconst n = ${i};\nconst { f } = await import(/* @vite-ignore */ \`../src/m\${n}.js\`);\ntest("a", () => expect(f(1)).toBe(${i + 2}));\n`);
else if (process.env.TWEAK === "dynamic") // node:test: every second test loads its module by a computed name
  for (let i = 0; i < files; i += 2)
    put(first, `test/m${i}.test.js`, `import assert from "node:assert";\nimport test from "node:test";\nconst n = ${i};\nconst { f } = await import(\`../src/m\${n}.js\`);\ntest("a", () => assert.equal(f(1), ${i + 2}));\n`);
git(first, "init", "-qb", "main"); git(first, "remote", "add", "origin", plan.origin);
git(first, "add", "-A"); git(first, "commit", "-qm", "project");
git(first, "worktree", "add", "-qb", "two", second);
deps1(first); deps1(second);
if (process.env.TWEAK === "pkg") execFileSync(join(homedir(), ".local/bin/uv"), ["pip", "install", "-q", "--python", join(second, "py/.venv/bin/python"), "attrs"]);
if (process.env.TWEAK === "data") put(second, "py/data/d0.json", '{"v":2}\n');
if (process.env.TWEAK === "hidden") put(second, "py/app/m0.py", "def f(x):\n    return 0\n");
if (docker) put(join(side.env.HOME, ".config/squeal"), "containers.json", JSON.stringify({ allow: { [plan.origin]: { enabled: true, targets: ["api"] } } }));
async function until(cwd, ms) { const t = now(); let c; do { c = await side.counts(cwd); if (c && c.passing === files && !c.failing) return { ok: true, ms: now() - t, c }; await sleep(400); } while (now() - t < ms); return { ok: false, c }; }
function dbs(dir, found = []) { for (const e of readdirSync(dir, { withFileTypes: true })) { const p = join(dir, e.name); if (e.isDirectory() && !/node_modules|\.venv/.test(e.name)) dbs(p, found); else if (/\.(sqlite|db)$/.test(e.name)) found.push(p); } return found; }
await side.start(first); await side.squeal(["start"], { cwd: first });
await side.squeal(["run", "--all", "--wait", process.env.LIMIT ?? "60000"], { cwd: first, ms: 220000 });
const ready = await until(first, Number(process.env.LIMIT ?? 60000));
await sleep(2000);
await side.start(second); await side.squeal(["start"], { cwd: second });
const took = await until(second, 25000);
const rec = { name, runner, docker: Boolean(docker), files, first: ready, second: took, stores: [] };
for (const p of dbs(work)) {
  const db = new DatabaseSync(p, { readOnly: true });
  const q = (s) => { try { return db.prepare(s).all(); } catch (e) { return String(e.message); } };
  const keys = q("SELECT worktree_id w, project p, path f, key k FROM test_file_keys");
  if (typeof keys === "string") continue;
  const wts = [...new Set(keys.map((r) => r.w))];
  const by = (w) => new Map(keys.filter((r) => r.w === w).map((r) => [r.p + ":" + r.f, r.k]));
  const [a, b] = wts.map(by);
  const known = q("SELECT s.worktree_id w, s.origin_kind o, count(*) n FROM known_states s JOIN checks c ON c.id=s.check_id WHERE c.kind='file' GROUP BY 1,2");
  const runs = q("SELECT worktree_id w, count(*) n FROM runs GROUP BY 1");
  const res = b ? q("SELECT count(*) n FROM results r JOIN checks c ON c.id=r.check_id JOIN test_file_keys k ON k.project=c.project AND k.path=c.test_path AND k.key=r.key WHERE c.kind='file' AND r.worktree_id<>k.worktree_id") : null;
  rec.stores.push({ p: p.replace(work, "."), wts, sizes: wts.map((w) => by(w).size), equal: b ? [...a].filter(([f, k]) => k && b.get(f) === k).length : null, sample: [...(a ?? [])].slice(0, 2).map(([f, k]) => [f, k, b?.get(f)]), known, runs, hitsAnotherWorktreeCouldTake: res,
    tables: process.env.TABLES ? q("SELECT name, sql FROM sqlite_master WHERE type='table'") : undefined });
}
// an edit in the second worktree
if (!process.env.NOEDIT) {
  put(second, plan.modulePath(55 % files), plan.moduleText(55 % files, true, 1));
  await side.toolCall("Edit", plan.modulePath(55 % files), second);
  const s = await side.status(second, ["--wait", "60000", plan.modulePath(55 % files)]);
  rec.afterEdit = { exit: s.code, counts: await side.counts(second) };
}
writeFileSync(out, JSON.stringify(rec, null, 1));
console.log(JSON.stringify(rec, null, 1).slice(0, 6000));
for (const c of [second, first]) await side.squeal(["stop"], { cwd: c }).catch(() => {});
