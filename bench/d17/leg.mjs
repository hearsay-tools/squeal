// The measured run of one runner: `node leg.mjs <arm> <install> <lane> <files> <out.json>`, started by job.sh.
import { execFileSync } from "node:child_process";
import { copyFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { project, put } from "../runners/project.mjs";
import { now, sleep } from "../runners/side.mjs";
import { Kit, said, seconds } from "./kit.mjs";
import { probe } from "./probe.mjs";

const [arm, install, lane, count, out] = process.argv.slice(2);
const docker = lane.startsWith("docker-");
const runner = lane.startsWith("vitest") ? "vitest" : lane.replace("docker-", "");
const files = Number(count);
const QUIET_CALLS = 30;
const NEWS_CALLS = 10;
const REST_MS = 60_000;
/** What the agent does after an edit: it waits with a name or without, or works on and is told. Three breaks each. */
const WAITS = ["told by a hook, asked every 250 ms", "told by a hook, asked every 20 ms"];

const kit = new Kit({ arm, install, lane, out, total: files + 1 }); // and the probe
const { side, meter, first, second } = kit;
const plan = project(runner, files, docker);
const extra = probe(runner);

function setUp() {
  plan.write(first);
  put(first, extra.path, extra.text);
  kit.commit(plan.origin, runner === "vitest" || runner === "jest" ? lane : undefined);
  // Permission for the whole repository, so the second worktree has it too.
  if (docker)
    put(
      join(side.env.HOME, ".config/squeal"),
      "containers.json",
      JSON.stringify({ allow: { [plan.origin]: { enabled: true, targets: ["api"] } } }),
    );
  if (runner === "pytest" && !docker)
    for (const cwd of [first, second]) {
      execFileSync("uv", ["venv", "-q", "--python", "3.13", join(cwd, "py/.venv")]);
      const python = join(cwd, "py/.venv/bin/python");
      execFileSync("uv", ["pip", "install", "-q", "--python", python, "pytest==9.2.0"]);
    }
}

let version = 0;
const setModule = (i, broken) =>
  put(first, plan.modulePath(i), plan.moduleText(i, broken, ++version));

/** Whether the answer to a wait is the edit's result. Without a name the exit code is 0 for a known failure too. */
function isResult({ code, text }, i, broken, named) {
  if (named) return code === (broken ? 1 : 0);
  return broken
    ? text.includes("FAIL") && text.includes(plan.testPath(i))
    : !text.includes("FAIL") && /\d+ test files current/.test(text);
}

/** An answer that says itself that something still runs or waits came before the result. That is no wrong answer. */
const isEarly = ({ text }) => /not current|not listed|pending|queued|running/.test(text);

/** An edit of the source file `i`, with new bytes each time, until the agent has its result. */
async function edit(i, broken, way) {
  const path = plan.modulePath(i);
  const what = broken ? "break" : "fix";
  const used = meter.seconds();
  setModule(i, broken);
  const from = now();
  const since = Date.now();
  let told = said(await side.toolCall("Edit", path, first), broken);
  let took = null;
  let after = () => {};
  if (way.startsWith("told by a hook")) {
    const step = way.includes("every 20 ms") ? 20 : 250;
    while (!told && seconds(from) < 60) {
      await sleep(step);
      told = said(await side.toolCall("Read", path, first), broken);
    }
    if (told) took = seconds(from);
    else kit.wrong(`${what} ${i}: never told`);
    kit.cell(`${what}, ${way}`, took);
    after = () => {
      const recorded = kit.recorded(plan.testPath(i), since);
      kit.cell(`${what}, ${way}: result in the store`, recorded === null ? null : recorded / 1000);
    };
  } else {
    const asked = { "the test": [plan.testPath(i)], "the source file": [path] }[way] ?? [];
    const ask = ["status", "--wait", "120000", ...asked];
    const reply = await side.squeal(ask, { cwd: first, ms: 180_000 });
    const answered = Date.now() - since;
    const holds = isResult(reply, i, broken, asked.length > 0);
    if (holds) took = seconds(from);
    else if (asked.length > 0 || !isEarly(reply))
      kit.wrong(`${what} ${i}, wait for ${way}`, `exit ${reply.code} ${reply.text}`);
    after = () => {
      const recorded = kit.recorded(plan.testPath(i), since);
      const says = reply.text.replace(/\s+/g, " ").slice(0, 300);
      kit.record.answers.push({ what, way, answered, recorded, holds, says });
    };
    kit.cell(`${what} until its result, wait for ${way}`, took);
    kit.cell(`processor seconds until the result of a ${what}`, meter.seconds() - used);
  }
  // What is left to tell goes out now, not in the next edit.
  await kit.quiet(first, 120_000);
  await side.toolCall("Read", path, first);
  after();
}

async function edits() {
  const turns = WAITS.length * 12;
  for (let n = 0; n < turns; n++) {
    for (const broken of [true, false]) {
      await edit(5 + n, broken, WAITS[n % WAITS.length]);
      await sleep(2000);
    }
    if (n < 0) {
      setModule(5 + n, false);
      await side.toolCall("Edit", plan.modulePath(5 + n), first);
      const used = meter.seconds();
      await sleep(REST_MS);
      kit.cell("processor seconds in the minute after an edit", meter.seconds() - used);
    }
  }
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
    kit.wrong("edit that reaches all: the probe does not fail", `exit ${reply.code} ${reply.text}`);
  kit.cell(
    "edit that reaches all tests, its first failure",
    reply.code === 1 ? seconds(from) : null,
  );
  const { ok, ended } = await kit.all(first, 1, "edit that reaches all");
  kit.cell("edit that reaches all tests, all results", ok ? (ended - from) / 1000 : null);
  kit.cell("processor seconds, edit that reaches all tests", meter.seconds() - used);
  await kit.restore();
  await kit.all(first, 0, "back to the first text");
}

const KINDS = {
  "before a tool call": () => side.preTool("Read", plan.modulePath(40), first),
  "after a tool call": () => side.toolCall("Read", plan.modulePath(40), first),
  prompt: () => side.prompt(first),
  Stop: () => side.stop(first),
};
async function hooks() {
  await kit.quiet(first, 120_000);
  for (const call of Object.values(KINDS)) await call(); // what is still to tell
  for (let n = 0; n < QUIET_CALLS; n++)
    for (const [kind, call] of Object.entries(KINDS)) {
      await sleep(50);
      const text = await call();
      if (said(text, true) || said(text, false)) kit.note(`news in a quiet ${kind}`);
      else kit.cell(`hook ${kind}, no news, ms`, side.took);
    }
  const module = { "after a tool call": 30, prompt: 31, Stop: 32 };
  for (let n = 0; n < NEWS_CALLS; n++)
    for (const [kind, i] of Object.entries(module)) {
      const broken = n % 2 === 0;
      setModule(i, broken);
      const ask = ["status", "--wait", "120000", plan.modulePath(i)];
      await side.squeal(ask, { cwd: first, ms: 180_000 });
      if (said(await KINDS[kind](), broken)) kit.cell(`hook ${kind}, with news, ms`, side.took);
      else kit.note(`no news in a ${kind} after a wait`);
    }
  await kit.restore();
  await kit.quiet(first, 120_000);
  for (let n = 0; n < NEWS_CALLS; n++) {
    await side.start(first);
    kit.cell("hook session start, Squeal runs already, ms", side.took);
    await sleep(500);
  }
}

async function session() {
  writeFileSync(join(side.env.HOME, "probe.log"), "");
  if (!(await kit.begin(first, "first run"))) return;
  await kit.quiet(first);
  await sleep(3000);
  await edits();
  copyFileSync(join(side.env.HOME, "probe.log"), `${out}.probe.log`);
  return;
  if (!docker) {
    await hooks();
    await kit.all(first, 0, "before the rest");
    await kit.quiet(first, 120_000);
    await sleep(10_000);
    await kit.rest(REST_MS);
  }
  await kit.begin(second, "new worktree");
}

setUp();
await kit.measure(session);
