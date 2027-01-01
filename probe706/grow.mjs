// PROBE BRANCH ONLY (032-706): prompt and Stop without news while one store grows step by step.
// node grow.mjs <arm> <install> <out.json>. PERF=1: a profile at steps 1, 2 and 4. A traced program writes /home/runner/probe-sql/log.
import { execFileSync, spawn } from "node:child_process";
import { appendFileSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { Kit, said, seconds } from "../bench/d17/kit.mjs";
import { put } from "../bench/runners/project.mjs";
import { now, sleep } from "../bench/runners/side.mjs";

const [arm, install, out] = process.argv.slice(2);
const { D17_PROJECT: source, D17_RESULTS: results, PERF: perf } = process.env;
const kit = new Kit({ arm, install, lane: "used", out, total: 2950 });
const { side, first } = kit;
side.name = arm === "stable" ? "stable" : "beta";
const state = join(first, ".git/squeal");
const SQL = "/home/runner/probe-sql/log";
const MODULE = "src/d17-probe.ts";
const TEST = "test/d17-probe.test.ts";
const quiet = { stdio: "ignore" };
const trees = [first];
let version = 0;
const text = (broken) =>
  `export const version = ${++version};\nexport const f = (x: number) => x + ${broken ? 2 : 1};\n`;
const packages = (cwd) => execFileSync("pnpm", ["install", "--frozen-lockfile"], { cwd, ...quiet });

function setUp() {
  rmSync(first, { recursive: true });
  mkdirSync(kit.second);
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
  packages(first);
}

function use(work, readOnly = true) {
  const db = new DatabaseSync(join(state, "store.sqlite"), { readOnly, timeout: 20_000 });
  try {
    return work(db);
  } finally {
    db.close();
  }
}

async function listed(cwd) {
  const from = now();
  let row = null;
  const sql =
    "SELECT count(k.key) AS keyed, count(*) AS n FROM test_file_keys k JOIN worktrees w ON w.id = k.worktree_id WHERE w.root = ?";
  while (seconds(from) < 600) {
    try {
      row = use((db) => db.prepare(sql).get(cwd));
      if (row.n > 2000 && row.keyed > 0.98 * row.n) return;
    } catch {
      // no table yet, or locked
    }
    await sleep(500);
  }
  throw new Error(`never listed ${JSON.stringify(row)}`);
}

async function stopAll() {
  for (const cwd of trees) await side.squeal(["stop"], { cwd });
  await sleep(3000);
}

/** A new daemon on every worktree, then an edit with its failure and its repair. */
async function work() {
  for (const cwd of trees) {
    await side.start(cwd);
    await side.squeal(["start"], { cwd });
    await listed(cwd);
  }
  for (const broken of [true, false]) {
    put(first, MODULE, text(broken));
    await side.toolCall("Edit", MODULE, first);
    const args = ["status", "--wait", "600000", TEST];
    const reply = await side.squeal(args, { cwd: first, ms: 660_000 });
    if (reply.code !== (broken ? 1 : 0)) kit.wrong("edit", `exit ${reply.code} ${reply.text}`);
  }
  await sleep(15_000);
}

const size = () => (existsSync(SQL) ? statSync(SQL).size : 0);
const KINDS = { prompt: () => side.prompt(first), Stop: () => side.stop(first) };

async function hooks(step) {
  for (const call of Object.values(KINDS)) await call();
  for (let n = 0; n < 12; n++)
    for (const [kind, call] of Object.entries(KINDS)) {
      await sleep(50);
      const from = size();
      const reply = await call();
      const news = said(reply, true) || said(reply, false);
      if (news) kit.note(`news in a quiet ${kind}, ${step}`);
      else kit.cell(`${step} | ${kind}`, side.took);
      if (from > 0)
        appendFileSync(`${out}.calls`, `${JSON.stringify({ step, kind, news, from, to: size() })}\n`);
    }
}

async function profile(step) {
  const data = `${out}.${step[0]}.perf`;
  const args = ["perf", "record", "-q", "-a", "-F", "999", "-g", "-o", data];
  const recorder = spawn("sudo", args, quiet);
  const ended = new Promise((done) => recorder.on("close", done));
  await sleep(2000);
  for (let n = 0; n < 10; n++)
    for (const call of Object.values(KINDS)) {
      await call();
      await sleep(50);
    }
  execFileSync("sudo", ["pkill", "-INT", "perf"]);
  await ended;
}

function about(step) {
  const tables = ["results", "runs", "known_states", "test_file_keys", "worktrees", "revisions"];
  const row = use((db) => tables.map((t) => `${t} ${db.prepare(`SELECT count(*) AS n FROM ${t}`).get().n}`));
  const mb = (f) => (existsSync(join(state, f)) ? Math.round(statSync(join(state, f)).size / 1e6) : 0);
  kit.note(`${step}: ${row.join(", ")}, store ${mb("store.sqlite")} MB, code ${mb("code.sqlite")} MB`);
  const logs = join(state, "logs");
  if (!existsSync(logs)) return;
  const slow = readdirSync(logs)
    .filter((f) => f.startsWith("daemon-"))
    .flatMap((f) => readFileSync(join(logs, f), "utf8").split("\n"))
    .filter((l) => l.includes("slow hook"));
  for (const line of slow.slice(-2)) kit.note(line.slice(0, 300));
}

/** Ten times as many results under older keys, by 5,000 older runs. */
function older() {
  use((db) => {
    const columns = db.prepare("SELECT name FROM pragma_table_info('results')").all().map((c) => c.name);
    const { id } = db.prepare("SELECT id FROM worktrees WHERE root = ?").get(first);
    db.exec("BEGIN IMMEDIATE");
    const run = db.prepare(
      "INSERT INTO runs(id, worktree_id, revision, test_files, log_dir, started_at, ended_at, end_state) SELECT ?, worktree_id, revision, test_files, log_dir, started_at - ?, ended_at - ?, end_state FROM runs WHERE ended_at IS NOT NULL AND worktree_id = ? ORDER BY started_at LIMIT 1",
    );
    for (let i = 1; i <= 5000; i++) run.run(`probe-${i}`, i * 60_000, i * 60_000, id);
    for (let k = 1; k <= 10; k++) {
      const value = {
        key: `substr('probe${k}-' || key, 1, 64)`,
        recorded_at: `recorded_at - ${k * 3_600_000}`,
        run_id: "'probe-' || (1 + check_id % 5000)",
      };
      const picked = columns.map((c) => value[c] ?? c).join(", ");
      db.exec(
        `INSERT OR IGNORE INTO results(${columns.join(", ")}) SELECT ${picked} FROM results WHERE key NOT LIKE 'probe%'`,
      );
    }
    db.exec("COMMIT");
  }, false);
}

async function step(name) {
  await work();
  await hooks(name);
  about(name);
  if (perf && !name.startsWith("3")) await profile(name);
  await stopAll();
}

setUp();
await kit.measure(async () => {
  const taken = await side.squeal(["import", results], { cwd: first, ms: 600_000 });
  if (taken.code !== 0) kit.wrong("import", taken.text);
  await side.squeal(["start"], { cwd: first });
  await listed(first);
  await sleep(10_000);
  await stopAll();
  await step("1 the CI results");
  execFileSync("python3", ["bench/d17/plant.py", results, state], quiet);
  await step("2 and the planted names");
  older();
  await step("3 and 5,000 older runs");
  for (let i = 1; i <= 3; i++) {
    const cwd = join(first, `../tree${i}`);
    kit.git(first, "worktree", "add", "-qb", `tree${i}`, cwd);
    packages(cwd);
    trees.push(cwd);
  }
  await step("4 and 3 more worktrees");
});
if (!kit.record.finished) process.exitCode = 1;
