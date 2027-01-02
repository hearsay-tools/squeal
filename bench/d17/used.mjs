// A long-used store of Squeal's own repository, 2,950 test files: `node used.mjs <arm> <install> used <files> <out.json>`.
// The project, its packages and its CI results are in $D17_PROJECT and $D17_RESULTS (d17-table.yml).
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { put } from "../runners/project.mjs";
import { now, sleep } from "../runners/side.mjs";
import { Kit, said, seconds } from "./kit.mjs";

const [arm, install, lane, count, out] = process.argv.slice(2);
const { D17_PROJECT: source, D17_RESULTS: results } = process.env;
const kit = new Kit({ arm, install, lane, out, total: Number(count) });
const { side, meter, first, second } = kit;
const state = join(first, ".git/squeal");
const MODULE = "src/d17-probe.ts";
const TEST = "test/d17-probe.test.ts";
let version = 0;
const text = (broken) =>
  `export const version = ${++version};\nexport const f = (x: number) => x + ${broken ? 2 : 1};\n`;

/** What git itself needs for the daemon's question here, and with less to do. Best and middle of 9. */
function gits() {
  const env = { ...side.env, GIT_OPTIONAL_LOCKS: "0" };
  const status = ["status", "--porcelain=v2", "--branch", "--no-ahead-behind", "-z", "--no-renames", "--ignore-submodules=all"];
  const ask = (name, args) => {
    const took = [];
    for (let n = 0; n < 9; n++) {
      const from = now();
      execFileSync("git", args, { cwd: first, env, stdio: ["ignore", "pipe", "ignore"], maxBuffer: 1 << 28 });
      took.push(now() - from);
    }
    took.sort((a, b) => a - b);
    kit.cell(`git: ${name}, ms`, took[4]);
  };
  const all = ["--untracked-files=all", "--ignored=matching"];
  ask("as the daemon asks", [...status, ...all]);
  ask("without ignored files", [...status, "--untracked-files=all"]);
  ask("without untracked files", [...status, "--untracked-files=no"]);
  ask("rev-parse HEAD", ["rev-parse", "HEAD"]);
  ask("config core", ["config", "-z", "--get-regexp", "^core\\."]);
  ask("one thread", ["-c", "core.preloadIndex=false", ...status, ...all]);
  kit.git(first, "update-index", "--untracked-cache");
  execFileSync("git", ["status"], { cwd: first, env: side.env, stdio: "ignore" });
  ask("with git's untracked cache, as the daemon asks", [...status, ...all]);
  const every = ["-c", "status.showUntrackedFiles=all", "-c", "core.untrackedCache=true"];
  execFileSync("git", [...every, "status"], { cwd: first, env: side.env, stdio: "ignore" });
  ask("with git's untracked cache of every file, as the daemon asks", [...every, ...status, ...all]);
  ask("with git's untracked cache of every file, without ignored files", [...every, ...status, "--untracked-files=all"]);
  ask("with git's untracked cache, without ignored files", [...status, "--untracked-files=all"]);
}

function setUp() {
  const quiet = { stdio: "ignore" };
  rmSync(first, { recursive: true });
  execFileSync("git", ["clone", "-q", source, first], quiet);
  kit.git(first, "checkout", "-q", "-B", "one");
  put(first, MODULE, text(false));
  put(
    first,
    TEST,
    `import { expect, test } from "vitest";\nimport { f } from "../src/d17-probe.js";\ntest("probe", () => expect(f(1)).toBe(2));\n`,
  );
  kit.git(first, "add", "-A");
  kit.git(first, "commit", "-qm", "probe");
  kit.git(first, "worktree", "add", "-qb", "two", second);
  for (const cwd of [first, second])
    execFileSync("pnpm", ["install", "--frozen-lockfile"], { cwd, ...quiet });
}

/** Test files of the worktree that have a key, and all of them. */
function keyed(cwd) {
  const path = join(state, "store.sqlite");
  if (!existsSync(path)) return [0, 0];
  try {
    const db = new DatabaseSync(path, { readOnly: true });
    try {
      const sql =
        "SELECT count(k.key) AS keyed, count(*) AS n FROM test_file_keys k JOIN worktrees w ON w.id = k.worktree_id WHERE w.root = ?";
      const row = db.prepare(sql).get(cwd);
      return [row.keyed, row.n];
    } finally {
      db.close();
    }
  } catch {
    return [0, 0]; // no table yet, or locked
  }
}
async function listed(cwd, what) {
  const from = now();
  while (seconds(from) < 900) {
    const [have, n] = keyed(cwd);
    if (n > 2000 && have > 0.98 * n) return true;
    await sleep(500);
  }
  kit.wrong(`${what}: the test files were never listed`, JSON.stringify(keyed(cwd)));
  return false;
}

async function edit(cwd, name, broken, ask) {
  const used = meter.seconds();
  put(cwd, MODULE, text(broken));
  const from = now();
  await side.toolCall("Edit", MODULE, cwd);
  const args = ["status", "--wait", "600000", ask];
  const reply = await side.squeal(args, { cwd, ms: 660_000 });
  kit.cell(name, seconds(from));
  kit.cell(`processor seconds, ${name}`, meter.seconds() - used);
  if (reply.code !== (broken ? 1 : 0)) kit.wrong(name, `exit ${reply.code} ${reply.text}`);
}

async function hooks() {
  const kinds = {
    "before a tool call": () => side.preTool("Read", MODULE, first),
    "after a tool call": () => side.toolCall("Read", MODULE, first),
    prompt: () => side.prompt(first),
    Stop: () => side.stop(first),
  };
  for (const call of Object.values(kinds)) await call();
  for (let n = 0; n < 30; n++)
    for (const [kind, call] of Object.entries(kinds)) {
      await sleep(50);
      const reply = await call();
      if (!said(reply, true) && !said(reply, false))
        kit.cell(`hook ${kind}, no news, ms`, side.took);
    }
}

setUp();
await kit.measure(async () => {
  const taken = await side.squeal(["import", results], { cwd: first, ms: 600_000 });
  kit.cell("import of the CI results", taken.ms / 1000);
  if (taken.code !== 0) kit.wrong("import", taken.text);
  writeFileSync(join(side.env.HOME, "probe.log"), "");
  const began = now();
  kit.note(execFileSync("git", ["--version"], { encoding: "utf8" }).trim());
  await side.squeal(["start"], { cwd: first });
  if (!(await listed(first, "first start"))) return;
  kit.cell("first start until all test files are listed", seconds(began));
  await sleep(15_000);
  await side.squeal(["stop"], { cwd: first });
  await sleep(3000);
  const plant = join(import.meta.dirname, "plant.py");
  kit.note(execFileSync("python3", [plant, results, state], { encoding: "utf8" }));
  const again = now();
  await side.start(first);
  kit.cell("hook session start on the long-used store, ms", side.took);
  await side.squeal(["start"], { cwd: first });
  await edit(first, "first edit right after a start, until its result", true, TEST);
  kit.cell("start of the long-used store until the first edit's result", seconds(again));
  await edit(first, "its repair", false, TEST);
  await sleep(20_000);
  for (let n = 0; n < 0; n++) {
    const named = n % 4 < 2;
    const broken = n % 2 === 0;
    const what = `${broken ? "break" : "fix"} until its result, wait for ${named ? "the test" : "the source file"}`;
    await edit(first, what, broken, named ? TEST : MODULE); // many test files read every source file
    await sleep(4000);
  }
  await sleep(30_000);
  writeFileSync(join(side.env.HOME, "probe.log"), "");
  const used = meter.seconds();
  await hooks();
  kit.cell("processor seconds of the hook rounds", meter.seconds() - used);
  copyFileSync(join(side.env.HOME, "probe.log"), `${out}.probe.log`);
  if (arm === "beta") gits();
  return;
  // eslint-disable-next-line no-unreachable
  await kit.rest();
  const joined = now();
  await side.start(second);
  await side.squeal(["start"], { cwd: second });
  if (!(await listed(second, "new worktree"))) return;
  kit.cell("new worktree until all test files are listed", seconds(joined));
  await edit(second, "new worktree, first edit until its result", true, TEST);
});
