// One leg on the sandbox: `node local.mjs <stable|beta> <install> <runner> <files> <out.json> [docker|measure]`.
// It writes every step as it ends, so a leg that is cut short keeps its steps.
// With `measure`, measure.mjs takes the place of the scripted session.
import { execFileSync } from "node:child_process";
import { cpSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { measure } from "./measure.mjs";
import { project, put } from "./project.mjs";
import { now, Side, sleep } from "./side.mjs";

const [name, install, runner, count, out, mode] = process.argv.slice(2);
const docker = mode === "docker" ? mode : undefined;
const measuring = mode === "measure";
const files = Number(count);
const deps = join(homedir(), "deps");
const work = join(homedir(), "work", `${docker ? "docker-" : ""}${runner}-${name}`);
const first = join(work, "one");
const second = join(work, "two");

rmSync(work, { recursive: true, force: true });
mkdirSync(first, { recursive: true });
const side = new Side(name, install, work);
const plan = project(runner, files, Boolean(docker));
const record = { side: name, runner, docker: Boolean(docker), files, steps: [] };
const git = (cwd, ...args) => execFileSync("git", args, { cwd, env: side.env, stdio: "pipe" });

/** The hook times are hundreds of numbers, so a measured record is one line. */
const save = () => writeFileSync(out, `${JSON.stringify(record, null, measuring ? 0 : 1)}\n`);

function step(title, fields) {
  record.steps.push({ step: title, ...fields });
  save();
  console.log(name, runner, docker ?? "", title, JSON.stringify(fields).slice(0, 300));
}

/** Polls the counts until `done` accepts them. */
async function until(cwd, done, limitMs, pollMs = 400) {
  const began = now();
  let counts = null;
  while (now() - began < limitMs) {
    counts = await side.counts(cwd);
    if (counts && done(counts)) return { ok: true, ms: now() - began, counts };
    await sleep(pollMs);
  }
  return { ok: false, ms: null, counts };
}
const allPass = (c) => c.passing === files && c.failing === 0;

function installRunners(cwd) {
  if (runner !== "pytest" && runner !== "node-test")
    cpSync(
      join(deps, runner === "jest" ? "jest" : "vitest", "node_modules"),
      join(cwd, "node_modules"),
      {
        recursive: true,
        verbatimSymlinks: true,
      },
    );
  if ((runner === "pytest" || runner === "mixed") && !docker) {
    // Not `python3 -m venv`: it writes the worktree's path into pyvenv.cfg, which is part
    // of the key in stable, so no second worktree could reuse a result.
    const uv = join(homedir(), ".local/bin/uv");
    const python = join(cwd, "py/.venv/bin/python");
    execFileSync(uv, ["venv", "-q", "--python", "3.13", join(cwd, "py/.venv")]);
    execFileSync(uv, ["pip", "install", "-q", "--python", python, "pytest==9.2.0"]);
  }
}

const version = new Map();
function setModule(cwd, i, broken) {
  version.set(i, (version.get(i) ?? 0) + 1);
  put(cwd, plan.modulePath(i), plan.moduleText(i, broken, version.get(i)));
}
async function breakAndFix(label, cwd, i) {
  const path = plan.modulePath(i);
  const kind = plan.python(i) ? "pytest" : runner === "mixed" ? "vitest" : runner;
  for (const broken of [true, false])
    step(`${label}, ${broken ? "break" : "fix"}`, {
      kind,
      edit: true,
      ...(await side.edit(cwd, path, () => setModule(cwd, i, broken), broken)),
    });
}

function setUp() {
  plan.write(first);
  git(first, "init", "-qb", "main");
  git(first, "remote", "add", "origin", plan.origin);
  git(first, "add", "-A");
  git(first, "commit", "-qm", "project");
  git(first, "worktree", "add", "-qb", "two", second);
  installRunners(first);
  installRunners(second);
  if (docker)
    // Permission for the whole repository, so the second worktree has it too.
    put(
      join(side.env.HOME, ".config/squeal"),
      "containers.json",
      JSON.stringify({ allow: { [plan.origin]: { enabled: true, targets: ["api"] } } }),
    );
}

async function session() {
  const began = now();
  await side.start(first);
  await side.squeal(["start"], { cwd: first });
  const all = await side.squeal(["run", "--all", "--wait", "600000"], { cwd: first, ms: 660_000 });
  step("full run", {
    ok: all.code === 0,
    exit: all.code,
    ms: all.ms,
    text: all.text.slice(0, 300),
  });
  const ready = await until(first, allPass, 600_000);
  step("first full pass", { ...ready, ms: ready.ok ? now() - began : null });
  if (!ready.ok) return;

  await sleep(3000);
  for (const i of [5, 6, 17, 28]) await breakAndFix("edit", first, i);
  return; // 032-1100 edits only
  for (const i of runner === "mixed" ? [20, 21] : [20])
    for (const broken of [true, false]) {
      const path = plan.dataPath(i);
      // Stable selects no node:test or pytest file for data it only opens (a known limit of both).
      if (plan.python(i) || runner === "node-test") continue;
      const text = broken ? `{"v":2}\n` : `{"v":1}\n\n`;
      const write = () => put(first, path, text);
      step(`data file, ${broken ? "break" : "fix"}`, {
        kind: "vitest or jest",
        ...(await side.edit(first, path, write, broken)),
      });
    }
  const { path: fresh, text } = plan.newTest;
  step("new failing test", await side.edit(first, fresh, () => put(first, fresh, text), true));
  rmSync(join(first, fresh));
  await side.toolCall("Bash", "x", first);
  step("new test removed", await until(first, allPass, 120_000));

  if (plan.setup) {
    const { path, good, bad } = plan.setup;
    put(first, path, bad);
    await side.toolCall("Edit", path, first);
    // A runner that cannot load its setup may report failures or "unknown"; an old pass is wrong.
    const settled = (c) => c.passing <= files - plan.reached && c.pending + c.stale === 0;
    step("setup file, break", await until(first, settled, 400_000));
    await sleep(3000);
    put(first, path, `${good}\n`);
    await side.toolCall("Edit", path, first);
    step("setup file, fix", await until(first, allPass, 600_000));
  }
  git(first, "add", "-A");
  git(first, "commit", "-qm", "edits");

  git(first, "checkout", "-qb", "other");
  for (let i = 0; i < files; i++) if (i % 10 < 3) setModule(first, i, false);
  git(first, "commit", "-qam", "other");
  await side.toolCall("Bash", "x", first);
  await side.squeal(["run", "--all", "--wait", "400000"], { cwd: first, ms: 460_000 });
  await until(first, allPass, 400_000);
  git(first, "checkout", "-q", "main");
  await side.toolCall("Bash", "x", first);
  await sleep(1000);
  step("back on the old branch", await until(first, allPass, 300_000));

  git(second, "merge", "-q", "--ff-only", "main");
  await side.start(second);
  await side.squeal(["start"], { cwd: second });
  const took = await until(second, allPass, 45_000);
  step("second worktree reuses the results", { ...took, of: files });
  await breakAndFix("second worktree", second, 55);
}

try {
  setUp();
  if (measuring) {
    record.hooks = side.hooks;
    await measure({
      side,
      plan,
      runner,
      files,
      first,
      second,
      git,
      step,
      until,
      allPass,
      breakAndFix,
    });
  } else await session();
  record.finished = true;
} catch (error) {
  step("error", { ok: false, text: String(error.stack).slice(0, 800) });
}
for (const cwd of [second, first]) await side.squeal(["stop"], { cwd }).catch(() => {});
save();
