// The measured run of one runner: `node leg.mjs <arm> <install> <lane> <files> <out.json>`, started by job.sh.
import { execFileSync } from "node:child_process";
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
/** The edits, by what the agent waits for afterwards: five of each. */
const WAITS = { test: "the test", source: "the source file", none: "no name" };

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
  kit.cell("processor seconds until the edit's result", meter.seconds() - used);
  const right = reply.code === (broken ? 1 : 0);
  if (!right)
    kit.wrong(
      `edit ${i} ${broken ? "break" : "fix"}, wait ${wait}`,
      `exit ${reply.code} ${reply.text}`,
    );
  kit.cell(`edit until its result, wait for ${WAITS[wait]}`, right ? took : null);
  for (let n = 0; told === null && n < 120; n++) {
    await sleep(250);
    if (said(await side.toolCall("Read", path, first), broken)) told = seconds(from);
  }
  if (told === null) kit.wrong(`edit ${i} ${broken ? "break" : "fix"}: never told`);
  kit.cell("edit until the agent is told", told);
}

async function edits() {
  for (let n = 0; n < 15; n++) {
    await edit(5 + Math.floor(n / 2), n % 2 === 0, Object.keys(WAITS)[n % 3]);
    if (!docker && (n === 6 || n === 11)) {
      const used = meter.seconds();
      await sleep(REST_MS);
      kit.cell("processor seconds in the minute after an edit", meter.seconds() - used);
    }
    await kit.quiet(first, 120_000);
    await sleep(2000);
  }
  setModule(5 + 7, false);
  await side.toolCall("Edit", plan.modulePath(12), first);
  await kit.quiet(first, 120_000);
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
}

async function session() {
  if (!(await kit.begin(first, "first run"))) return;
  await kit.quiet(first);
  await sleep(3000);
  await edits();
  await broad();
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
