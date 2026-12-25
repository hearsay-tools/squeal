// A syntax error made by an edit. node syn.mjs <stable|beta> <install> <where: module|test|wrong> <out> [vitest|jest|node-test|pytest]
// 6 files, all pass. One edit breaks one file, the next repairs it. `wrong` is the control: a wrong value, no syntax error.
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { project, put } from "./project.mjs";
import { Side } from "./side.mjs";
const [name, install, where, out, runner = "pytest"] = process.argv.slice(2);
const work = join(homedir(), "work", out.replace(/[^a-z0-9-]/gi, "_")), dir = join(work, "one");
rmSync(work, { recursive: true, force: true }); mkdirSync(dir, { recursive: true });
const side = new Side(name, install, work), plan = project(runner, 6, false);
const git = (...a) => execFileSync("git", a, { cwd: dir, env: side.env, stdio: "pipe" });
plan.write(dir);
if (runner === "vitest" || runner === "jest") symlinkSync(join(homedir(), "deps", runner, "node_modules"), join(dir, "node_modules"));
git("init", "-qb", "main"); git("remote", "add", "origin", plan.origin); git("add", "-A"); git("commit", "-qm", "p");
if (runner === "pytest") { const uv = join(homedir(), ".local/bin/uv"); execFileSync(uv, ["venv", "-q", "--python", "3.13", join(dir, "py/.venv")]); execFileSync(uv, ["pip", "install", "-q", "--python", join(dir, "py/.venv/bin/python"), "pytest==9.2.0"]); }
const rec = { name, where, hooks: [] };
const hook = side.hook.bind(side);
side.hook = async (...a) => { const text = await hook(...a); if (text) rec.hooks.push(`${a[0]}: ${String(text).slice(0, 700)}`); return text; };
await side.start(dir); await side.squeal(["start"], { cwd: dir });
const all = await side.squeal(["run", "--all", "--wait", "60000"], { cwd: dir, ms: 90000 });
rec.all = { exit: all.code, text: all.text.slice(0, 300) }; rec.before = await side.counts(dir);
const path = where === "test" ? (runner === "pytest" ? "py/tests/test_m0.py" : "test/m0.test.js") : plan.modulePath(0), good = readFileSync(join(dir, path), "utf8");
const bad = where === "wrong" ? plan.moduleText(0, true, 1) : `${good}broken = (\n`;
rec.broken = await side.edit(dir, path, () => put(dir, path, bad), true, 30000);
rec.brokenCounts = await side.counts(dir);
rec.brokenStatus = (await side.squeal(["status", "--full"], { cwd: dir })).text.slice(0, 1500);
const again = await side.squeal(["run", "--all", "--wait", "30000"], { cwd: dir, ms: 60000 });
rec.brokenRunAll = { exit: again.code, text: again.text.slice(0, 600) };
rec.repaired = await side.edit(dir, path, () => put(dir, path, good), false, 30000);
rec.after = await side.counts(dir);
writeFileSync(out, JSON.stringify(rec, null, 1)); console.log(JSON.stringify(rec, null, 1));
await side.squeal(["stop"], { cwd: dir }).catch(() => {});
