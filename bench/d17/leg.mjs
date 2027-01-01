// One measured run: `node leg.mjs <arm> <install> <runner> <files> <out.json>`, started by job.sh.
// An arm is `stable`, `beta`, or `control`, which is stable a second time. Every cell is a list of numbers.
import { execFileSync } from "node:child_process";
import { cpSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { project, put } from "../runners/project.mjs";
import { now, sleep } from "../runners/side.mjs";
import { Meter } from "./meter.mjs";
import { probe } from "./probe.mjs";
import { MeteredSide } from "./side.mjs";

const [arm, install, lane, count, out] = process.argv.slice(2);
const runner = lane.startsWith("vitest") ? "vitest" : lane;
const files = Number(count);
const total = files + 1; // and the probe
const work = join(homedir(), "work", `${lane}-${arm}`);
const [first, second] = [join(work, "one"), join(work, "two")];
const LONG = 1_500_000;
const QUIET_CALLS = 30;
const NEWS_CALLS = 10;
const REST_MS = 60_000;
/** The edits, by what the agent waits for afterwards: five of each. */
const WAITS = ["test", "source", "none"];

rmSync(work, { recursive: true, force: true });
mkdirSync(first, { recursive: true });
const meter = new Meter(process.env.D17_CGROUP, `${lane}-${arm}-${process.pid}`);
const side = new MeteredSide(arm === "beta" ? "beta" : "stable", install, work, meter);
const plan = project(runner, files, false);
const extra = probe(runner);
const record = { arm, lane, files: total, cells: {}, wrong: [], notes: [], hooks: side.hooks };

const save = () => writeFileSync(out, `${JSON.stringify(record)}\n`);
const round = (n) => Math.round(n * 1000) / 1000;
function cell(name, value) {
  record.cells[name] ??= [];
  record.cells[name].push(value === null ? null : round(value));
  save();
  console.log(arm, lane, name, value === null ? "-" : round(value));
}
/** A result that is not what the edit did. It stands above every time in the table. */
function wrong(what, more = "") {
  record.wrong.push(`${what} ${more}`.trim().slice(0, 400));
  save();
  console.log("WRONG", arm, lane, what, more);
}
const git = (cwd, ...args) => execFileSync("git", args, { cwd, env: side.env, stdio: "pipe" });
const seconds = (from) => (now() - from) / 1000;

/** Until nothing runs or waits, asked once a second. */
async function quiet(cwd, limit = LONG) {
  const from = now();
  while (now() - from < limit) {
    const { json } = await side.status(cwd);
    const phases = json?.testFilesByPhase ?? {};
    const open =
      (phases.running ?? 0) + (phases.queued ?? 0) + (json?.testFileCounts?.pending ?? 0);
    if (json?.testFileCounts && open === 0) return true;
    await sleep(1000);
  }
  record.notes.push("never came to rest");
  return false;
}

/** Asks for every result; true when each file has one and only `failing` of them fail. */
async function all(cwd, failing, what) {
  const reply = await side.squeal(["run", "--all", "--wait", String(LONG)], {
    cwd,
    ms: LONG + 60_000,
  });
  const ended = now();
  let counts = null;
  for (let tries = 0; tries < 40; tries++) {
    counts = await side.counts(cwd);
    if (counts?.passing === total - failing && counts.failing === failing)
      return { ok: true, ended };
    await sleep(250);
  }
  wrong(
    `${what}: not every file has its right result`,
    `exit ${reply.code} ${JSON.stringify(counts)}`,
  );
  return { ok: false, ended };
}

function setUp() {
  plan.write(first);
  put(first, extra.path, extra.text);
  git(first, "init", "-qb", "main");
  git(first, "remote", "add", "origin", plan.origin);
  git(first, "add", "-A");
  git(first, "commit", "-qm", "project");
  git(first, "worktree", "add", "-qb", "two", second);
  for (const cwd of [first, second]) {
    if (runner === "vitest" || runner === "jest")
      cpSync(join(homedir(), "deps", lane, "node_modules"), join(cwd, "node_modules"), {
        recursive: true,
        verbatimSymlinks: true,
      });
    if (runner === "pytest") {
      execFileSync("uv", ["venv", "-q", "--python", "3.13", join(cwd, "py/.venv")]);
      const python = join(cwd, "py/.venv/bin/python");
      execFileSync("uv", ["pip", "install", "-q", "--python", python, "pytest==9.2.0"]);
    }
  }
}

let version = 0;
const setModule = (i, broken) =>
  put(first, plan.modulePath(i), plan.moduleText(i, broken, ++version));
const said = (text, broken) => (broken ? /FAIL/ : /recovered|PASS/).test(text);

/** An edit of the source file `i`, with new bytes each time, and the agent's wait for its result. */
async function edit(i, broken, wait) {
  const path = plan.modulePath(i);
  const asked = { test: [plan.testPath(i)], source: [path], none: [] }[wait];
  const used = meter.seconds();
  setModule(i, broken);
  const from = now();
  let told = said(await side.toolCall("Edit", path, first), broken) ? seconds(from) : null;
  const reply = await side.squeal(["status", "--wait", "120000", ...asked], {
    cwd: first,
    ms: 180_000,
  });
  const took = seconds(from);
  cell("processor seconds until the edit's result", meter.seconds() - used);
  const right = reply.code === (broken ? 1 : 0);
  if (!right)
    wrong(
      `edit ${i} ${broken ? "break" : "fix"}, wait ${wait}`,
      `exit ${reply.code} ${reply.text}`,
    );
  cell(
    `edit until its result, wait for ${{ test: "the test", source: "the source file", none: "no name" }[wait]}`,
    right ? took : null,
  );
  for (let n = 0; told === null && n < 120; n++) {
    await sleep(250);
    if (said(await side.toolCall("Read", path, first), broken)) told = seconds(from);
  }
  if (told === null) wrong(`edit ${i} ${broken ? "break" : "fix"}: never told`);
  cell("edit until the agent is told", told);
}

async function edits() {
  for (let n = 0; n < 15; n++) {
    await edit(5 + Math.floor(n / 2), n % 2 === 0, WAITS[n % 3]);
    if (n === 6 || n === 11) {
      const used = meter.seconds();
      await sleep(REST_MS);
      cell("processor seconds in the minute after an edit", meter.seconds() - used);
    }
    await quiet(first, 120_000);
    await sleep(2000);
  }
  setModule(5 + 7, false);
  await side.toolCall("Edit", plan.modulePath(12), first);
  await quiet(first, 120_000);
}

/** The shared module changes: every file runs again, and only the probe fails. */
async function broad() {
  const used = meter.seconds();
  put(first, extra.core, extra.broken);
  const from = now();
  await side.toolCall("Edit", extra.core, first);
  const reply = await side.squeal(["status", "--wait", "600000", extra.path], {
    cwd: first,
    ms: 660_000,
  });
  if (reply.code !== 1)
    wrong("edit that reaches all: the probe does not fail", `exit ${reply.code} ${reply.text}`);
  cell("edit that reaches all tests, its first failure", reply.code === 1 ? seconds(from) : null);
  const { ok, ended } = await all(first, 1, "edit that reaches all");
  cell("edit that reaches all tests, all results", ok ? (ended - from) / 1000 : null);
  cell("processor seconds, edit that reaches all tests", meter.seconds() - used);
  git(first, "checkout", "-q", "--", ".");
  await side.toolCall("Bash", "x", first);
  await all(first, 0, "back to the first text");
}

const KINDS = {
  "before a tool call": () => side.preTool("Read", plan.modulePath(40), first),
  "after a tool call": () => side.toolCall("Read", plan.modulePath(40), first),
  prompt: () => side.prompt(first),
  Stop: () => side.stop(first),
};
async function hooks() {
  await quiet(first, 120_000);
  for (const call of Object.values(KINDS)) await call(); // what is still to tell
  for (let n = 0; n < QUIET_CALLS; n++)
    for (const [kind, call] of Object.entries(KINDS)) {
      await sleep(50);
      const text = await call();
      if (said(text, true) || said(text, false)) record.notes.push(`news in a quiet ${kind}`);
      else cell(`hook ${kind}, no news, ms`, side.took);
    }
  const module = { "after a tool call": 30, prompt: 31, Stop: 32 };
  for (let n = 0; n < NEWS_CALLS; n++)
    for (const [kind, i] of Object.entries(module)) {
      const broken = n % 2 === 0;
      setModule(i, broken);
      const ask = ["status", "--wait", "120000", plan.modulePath(i)];
      await side.squeal(ask, { cwd: first, ms: 180_000 });
      if (said(await KINDS[kind](), broken)) cell(`hook ${kind}, with news, ms`, side.took);
      else record.notes.push(`no news in a ${kind} after a wait`);
    }
  git(first, "checkout", "-q", "--", ".");
  await side.toolCall("Bash", "x", first);
}

async function rest() {
  await all(first, 0, "before the rest");
  await quiet(first, 120_000);
  await sleep(10_000);
  const before = meter.look();
  const used = meter.seconds();
  const from = meter.samples.length;
  await sleep(REST_MS);
  cell("processor seconds in a minute at rest", meter.seconds() - used);
  record.notes.push(`daemon alone at rest ${round(meter.look().daemon - before.daemon)} s`);
  const at = meter.samples.slice(from).sort((a, b) => a - b);
  cell("memory at rest, MiB", at[at.length >> 1] / 2 ** 20);
}

async function session() {
  const used = meter.seconds();
  const from = now();
  await side.start(first);
  cell("hook session start, ms", side.took);
  await side.squeal(["start"], { cwd: first });
  const full = await all(first, 0, "first run");
  cell("first run, all results", full.ok ? (full.ended - from) / 1000 : null);
  cell("processor seconds, first run", meter.seconds() - used);
  if (!full.ok) return;
  await quiet(first);
  await sleep(3000);
  await edits();
  await broad();
  await hooks();
  await rest();
  const began = now();
  const spent = meter.seconds();
  await side.start(second);
  await side.squeal(["start"], { cwd: second });
  const joined = await all(second, 0, "new worktree");
  cell("new worktree, all results", joined.ok ? (joined.ended - began) / 1000 : null);
  cell("processor seconds, new worktree", meter.seconds() - spent);
  cell("memory, highest, MiB", meter.samples.reduce((a, b) => Math.max(a, b), 0) / 2 ** 20);
  record.finished = true;
}

setUp();
const watch = meter.watch();
try {
  await session();
} catch (error) {
  record.notes.push(`error ${String(error.stack).slice(0, 800)}`);
}
watch.stop();
for (const cwd of [second, first]) await side.squeal(["stop"], { cwd }).catch(() => {});
record.left = meter.kill();
save();
