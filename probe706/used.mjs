// PROBE BRANCH ONLY (032-706), from bench/d17/used.mjs: the hooks without news on a long-used store.
// node used.mjs <arm> <install> <out.json>
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { Kit, said, seconds } from "../bench/d17/kit.mjs";
import { put } from "../bench/runners/project.mjs";
import { now, sleep } from "../bench/runners/side.mjs";

const [arm, install, out] = process.argv.slice(2);
const { D17_PROJECT: source, D17_RESULTS: results } = process.env;
const kit = new Kit({ arm, install, lane: "used", out, total: 2950 });
const { side, first } = kit;
side.name = arm === "stable" ? "stable" : "beta";
const state = join(first, ".git/squeal");
const MODULE = "src/d17-probe.ts";
const TEST = "test/d17-probe.test.ts";
const quiet = { stdio: "ignore" };
let version = 0;
const text = (broken) =>
  `export const version = ${++version};\nexport const f = (x: number) => x + ${broken ? 2 : 1};\n`;

function setUp() {
  rmSync(first, { recursive: true });
  mkdirSync(kit.second); // the kit stops Squeal there too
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
  execFileSync("pnpm", ["install", "--frozen-lockfile"], { cwd: first, ...quiet });
}

function ask(sql, ...values) {
  const db = new DatabaseSync(join(state, "store.sqlite"), { readOnly: true, timeout: 5000 });
  try {
    return db.prepare(sql).get(...values);
  } finally {
    db.close();
  }
}

async function listed() {
  const from = now();
  let row = null;
  while (seconds(from) < 600) {
    try {
      row = ask(
        "SELECT count(k.key) AS keyed, count(*) AS n FROM test_file_keys k JOIN worktrees w ON w.id = k.worktree_id WHERE w.root = ?",
        first,
      );
      if (row.n > 2000 && row.keyed > 0.98 * row.n) return;
    } catch {
      // no table yet, or locked
    }
    await sleep(500);
  }
  throw new Error(`the test files were never listed ${JSON.stringify(row)}`);
}

async function edit(broken) {
  put(first, MODULE, text(broken));
  await side.toolCall("Edit", MODULE, first);
  const args = ["status", "--wait", "600000", TEST];
  const reply = await side.squeal(args, { cwd: first, ms: 660_000 });
  if (reply.code !== (broken ? 1 : 0)) kit.wrong("edit", `exit ${reply.code} ${reply.text}`);
}

const KINDS = {
  "before a tool call": () => side.preTool("Read", MODULE, first),
  "after a tool call": () => side.toolCall("Read", MODULE, first),
  prompt: () => side.prompt(first),
  Stop: () => side.stop(first),
};

/** `kinds` in turn, 50 ms apart, 30 times. What is still to tell goes out before. */
async function hooks(label, kinds) {
  for (const kind of kinds) await KINDS[kind]();
  for (let n = 0; n < 30; n++)
    for (const kind of kinds) {
      await sleep(50);
      const reply = await KINDS[kind]();
      if (said(reply, true) || said(reply, false)) kit.note(`news in a quiet ${kind}`);
      else kit.cell(`${label} | ${kind}`, side.took);
    }
}

function about() {
  const tables = ["results", "runs", "known_states", "test_file_keys", "worktrees"];
  const rows = tables.map((t) => `${t} ${ask(`SELECT count(*) AS n FROM ${t}`).n}`);
  kit.note(`store: ${rows.join(", ")}`);
  const logs = join(state, "logs");
  if (!existsSync(logs)) return;
  const slow = readdirSync(logs)
    .filter((f) => f.startsWith("daemon-"))
    .flatMap((f) => readFileSync(join(logs, f), "utf8").split("\n"))
    .filter((l) => l.includes("slow hook"));
  for (const line of slow.slice(-8)) kit.note(line.slice(0, 300));
}

setUp();
await kit.measure(async () => {
  const taken = await side.squeal(["import", results], { cwd: first, ms: 600_000 });
  if (taken.code !== 0) kit.wrong("import", taken.text);
  await side.squeal(["start"], { cwd: first });
  await listed();
  await sleep(15_000);
  await side.squeal(["stop"], { cwd: first });
  await sleep(3000);
  const plant = ["bench/d17/plant.py", results, state];
  kit.note(execFileSync("python3", plant, { encoding: "utf8" }).trim().replaceAll("\n", "; "));
  await side.start(first);
  await side.squeal(["start"], { cwd: first });
  await listed();
  await edit(true);
  await edit(false);
  await sleep(20_000);
  await hooks("1 as in the table", Object.keys(KINDS));
  await sleep(5000);
  await hooks("2 these two alone", ["prompt", "Stop"]);
  about();
});
if (!kit.record.finished) process.exitCode = 1;
