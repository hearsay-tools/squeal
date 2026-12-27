// A runner process that dies after its first file. node die.mjs <stable|beta> <install> <runner> <out> [docker] ; MODE=kill|exit|hang|ok
import { execFileSync } from "node:child_process";
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync, existsSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { project, put } from "./project.mjs";
import { now, Side, sleep } from "./side.mjs";
const [name, install, runner, out, docker] = process.argv.slice(2);
const mode = process.env.MODE ?? "kill", deps = join(homedir(), "deps");
const work = join(homedir(), "work", out.replace(/[^a-z0-9-]/gi, "_")), first = join(work, "one");
rmSync(work, { recursive: true, force: true }); mkdirSync(first, { recursive: true });
const side = new Side(name, install, work), plan = project(runner, 3, Boolean(docker));
const git = (...a) => execFileSync("git", a, { cwd: first, env: side.env, stdio: "pipe" });
plan.write(first);
const log = join(work, "ran.log"), py = runner === "pytest", dir = py ? "py/tests" : "test";
const cfg = JSON.parse(readFileSync(join(first, "squeal.config.json"))); 
if (mode === "hang") cfg.runner = { ...(cfg.runner ?? {}), timeoutMs: 12000 };
put(first, "squeal.config.json", JSON.stringify(cfg));
const file = (i) => (py ? `${dir}/test_m${i}.py` : `${dir}/m${i}.test.js`);
const mark = (i) => { const p = join(first, file(i)), old = readFileSync(p, "utf8");
  // every file writes a line when it starts
  const w = docker ? "" : py ? `open(${JSON.stringify(log)}, "a").write("${i}\\n")\n` : runner === "jest" ? `require("node:fs").appendFileSync(${JSON.stringify(log)}, "${i}\\n");\n` : `import { appendFileSync } from "node:fs";\nappendFileSync(${JSON.stringify(log)}, "${i}\\n");\n`;
  let bad = "";
  if (i === 1 && mode !== "ok") {
    if (py) bad = mode === "kill" ? "import os, signal, time\n\n\ndef test_dies():\n    time.sleep(0.3)\n    os.kill(os.getpid(), signal.SIGKILL)\n" : mode === "exit" ? "import os, time\n\n\ndef test_dies():\n    time.sleep(0.3)\n    os._exit(1)\n" : "import time\n\n\ndef test_dies():\n    time.sleep(600)\n";
    else bad = mode === "hang" || mode === "stop" ? `test("dies", () => new Promise((r) => setTimeout(r, 600000)), 700000);\n` : `test("dies", async () => { await new Promise((r) => setTimeout(r, 300)); process.kill(process.pid, "SIGKILL"); });\n`;
  }
  writeFileSync(p, w + old + bad); };
// pytest imports every module before the first test, so the mark is per collection there
for (const i of [0, 1, 2]) mark(i);
git("init", "-qb", "main"); git("remote", "add", "origin", plan.origin); git("add", "-A"); git("commit", "-qm", "p");
if (!docker) {
  if (runner === "jest" || runner === "vitest") cpSync(join(deps, runner, "node_modules"), join(first, "node_modules"), { recursive: true, verbatimSymlinks: true });
  if (py) { const uv = join(homedir(), ".local/bin/uv"); execFileSync(uv, ["venv", "-q", "--python", "3.13", join(first, "py/.venv")]); execFileSync(uv, ["pip", "install", "-q", "--python", join(first, "py/.venv/bin/python"), "pytest==9.2.0"]); }
} else put(join(side.env.HOME, ".config/squeal"), "containers.json", JSON.stringify({ allow: { [plan.origin]: { enabled: true, targets: ["api"] } } }));
await side.start(first); await side.squeal(["start"], { cwd: first });
const snap = () => { const p = join(first, ".git/squeal/store.sqlite"); if (!existsSync(p)) return null; const db = new DatabaseSync(p, { readOnly: true });
  const q = (s) => { try { return db.prepare(s).all(); } catch (e) { return String(e.message); } };
  return { files: q("SELECT c.test_path f, s.outcome o, s.validity v, s.summary s FROM known_states s JOIN checks c ON c.id=s.check_id WHERE c.kind='file' ORDER BY 1"), tests: q("SELECT c.test_path f, count(*) n, min(s.outcome) a, max(s.outcome) b FROM known_states s JOIN checks c ON c.id=s.check_id WHERE c.kind='test' GROUP BY 1"), runs: q("SELECT * FROM runs").length ?? q("SELECT * FROM runs") }; };
const rec = { name, runner, docker: Boolean(docker), mode, at: [] };
if (mode === "stop") {
  const running = side.squeal(["run", "--all", "--wait", "60000"], { cwd: first, ms: 70000 });
  // stop once the hanging test has been going for a while
  await sleep(Number(process.env.AFTER ?? 12000));
  rec.before = snap(); rec.countsBefore = await side.counts(first);
  const act = process.env.ACT ?? "stop"; rec.act = act;
  if (act === "session-end") { const t = now(), text = await side.hook("session-end", { hook_event_name: "SessionEnd", reason: "other" }, first); rec.stop = { ms: now() - t, text: String(text).slice(0, 300) }; }
  else { const s = await side.squeal([act], { cwd: first, ms: 60000 }); rec.stop = { exit: s.code, ms: s.ms, text: s.text.slice(0, 500) }; }
  rec.after = snap();
  // `squeal ps` starts nothing; the runs that a restarted daemon makes again show in the second look
  if (act !== "stop") { await sleep(20000); rec.later = snap(); rec.ps = (await side.squeal(["ps"], { cwd: first })).text.slice(0, 900); } const r = await running; rec.runAll = { exit: r.code, ms: r.ms, text: r.text.slice(0, 700) };
  writeFileSync(out, JSON.stringify(rec, null, 1)); console.log(JSON.stringify(rec, null, 1)); await side.squeal(["stop"], { cwd: first }).catch(() => {}); process.exit(0);
}
const all = await side.squeal(["run", "--all", "--wait", "25000"], { cwd: first, ms: 40000 });
rec.runAll = { exit: all.code, ms: all.ms, text: all.text.slice(0, 1500) };
for (const wait of [1000, 14000]) { await sleep(wait); rec.at.push({ counts: await side.counts(first), snap: snap(), ran: existsSync(log) ? readFileSync(log, "utf8").replace(/\n/g, "") : null }); }
rec.status = (await side.squeal(["status"], { cwd: first })).text.slice(0, 2500);
writeFileSync(out, JSON.stringify(rec, null, 1)); console.log(JSON.stringify(rec, null, 1));
await side.squeal(["stop"], { cwd: first }).catch(() => {});
