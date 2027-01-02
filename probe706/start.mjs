// PROBE BRANCH ONLY (032-706): prompt and Stop without news, and right after a start with three worktrees more.
// node start.mjs <arm> <install> <out.json>, made from pair.mjs for 032-1413. PERF=1 records a profile of each scene.
import { execFileSync, spawn } from "node:child_process";
import { appendFileSync, existsSync, mkdirSync, readdirSync, readFileSync, renameSync, rmSync, statSync, symlinkSync, writeFileSync } from "node:fs";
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

/** The last look at each daemon and store process, also of those that ended: stable has a daemon per worktree. */
const roots = new Map();
const ROOT = /--serve-live-inherited| daemon @|^squeal \S+ (store|check) |store-process/;

function processes() {
  const all = new Map();
  for (const p of readdirSync("/proc").filter((p) => /^\d+$/.test(p))) {
    try {
      const text = readFileSync(`/proc/${p}/stat`, "utf8");
      const rest = text.slice(text.lastIndexOf(")") + 2).split(" ").map(Number);
      const line = readFileSync(`/proc/${p}/cmdline`, "utf8").replaceAll("\0", " ");
      const own = (rest[11] + rest[12]) / 100;
      const reaped = (rest[13] + rest[14]) / 100;
      all.set(Number(p), { parent: rest[1], own, reaped, born: rest[19], root: ROOT.test(line), line });
    } catch {
      // it ended
    }
  }
  return all;
}

function threadsOf(pid) {
  const threads = {};
  for (const t of readdirSync(`/proc/${pid}/task`)) {
    try {
      const text = readFileSync(`/proc/${pid}/task/${t}/stat`, "utf8");
      const rest = text.slice(text.lastIndexOf(")") + 2).split(" ");
      const name = text.slice(text.indexOf("(") + 1, text.lastIndexOf(")"));
      threads[name] = (threads[name] ?? 0) + (Number(rest[11]) + Number(rest[12])) / 100;
    } catch {
      // it ended
    }
  }
  return threads;
}

function ioOf(pid) {
  const lines = readFileSync(`/proc/${pid}/io`, "utf8").trim().split("\n");
  return Object.fromEntries(lines.map((l) => l.split(": ")).map(([name, n]) => [name, Number(n)]));
}

/** Processor time so far of every daemon and store process, and of what they started (reaped and alive). */
function spent() {
  const all = processes();
  for (const [pid, of] of all) {
    if (!of.root) continue;
    const seen = { line: of.line.slice(0, 90), whole: of.own, children: of.reaped, threads: {}, io: {} };
    for (const [p, below] of all) {
      if (p === pid || below.root) continue;
      let at = below;
      for (let n = 0; at && !at.root && at.parent !== pid && n < 20; n++) at = all.get(at.parent);
      if (at && !at.root && at.parent === pid) seen.children += below.own + below.reaped;
    }
    try {
      seen.threads = threadsOf(pid);
      seen.io = ioOf(pid);
    } catch {
      // it ended
    }
    roots.set(`${pid} ${of.born}`, seen);
  }
  const sum = { pid: 0, processes: roots.size, all: kit.meter.seconds(), whole: 0, children: 0, threads: {}, io: {} };
  for (const seen of roots.values()) {
    sum.whole += seen.whole;
    sum.children += seen.children;
    for (const kind of ["threads", "io"])
      for (const [name, n] of Object.entries(seen[kind])) sum[kind][name] = (sum[kind][name] ?? 0) + n;
  }
  return sum;
}

const mark = (scene, what) =>
  appendFileSync(`${out}.marks`, `${JSON.stringify({ scene, what, at: Number(process.hrtime.bigint()) / 1e9, spent: spent() })}\n`);

function more(n) {
  const made = [];
  for (let i = 0; i < n; i++) {
    const name = `tree${trees.length}`;
    const cwd = join(first, `../${name}`);
    kit.git(first, "worktree", "add", "-qb", name, cwd);
    packages(cwd);
    trees.push(cwd);
    made.push(cwd);
  }
  return made;
}


/** Both versions use the same worktrees. Each has a store of its own, which takes its place while it runs. */
const aside = (v) => join(process.env.STORES, v);
let present = null;
function use268or270(v) {
  if (present === v) return;
  if (present && existsSync(state)) renameSync(state, aside(present));
  if (existsSync(aside(v))) renameSync(aside(v), state);
  rmSync(install, { force: true });
  symlinkSync(join(process.env.VERSIONS, v), install);
  present = v;
}
const tell = (v, k, what, value) => kit.note(`ROW ${JSON.stringify({ v, k, what, value })}`);

/** Starts it, and ends the whole run with what it says if it does not. */
async function begin(cwd) {
  const reply = await side.squeal(["start"], { cwd });
  const logs = join(state, "logs");
  if (reply.code === 0 && existsSync(logs)) return;
  const text = existsSync(logs) ? readdirSync(logs).map((f) => readFileSync(join(logs, f), "utf8").slice(-1500)).join("\n") : "no logs";
  throw new Error(`squeal start in ${cwd}: ${reply.code} ${reply.text.slice(0, 600)} | ${text}`.replaceAll("\n", " / "));
}

async function four(v, k) {
  const from = now();
  for (const [n, cwd] of trees.entries()) {
    await side.start(cwd);
    tell(v, k, `four: hook session start ${n + 1}`, side.took);
    await begin(cwd);
    tell(v, k, `four: squeal start ${n + 1} returned after s`, seconds(from));
  }
  await Promise.all(trees.map(listed));
  tell(v, k, "four: all listed after s", seconds(from));
}

async function ask(v, k) {
  await side.start(first);
  tell(v, k, "ask: hook session start", side.took);
  await side.prompt(first);
  tell(v, k, "ask: prompt right after", side.took);
  const reply = await side.squeal(["status", "--wait", "120000", MODULE], { cwd: first, ms: 150_000 });
  tell(v, k, "ask: status --wait file, s", side.took / 1000);
  tell(v, k, "ask: its answer", `${reply.code} ${reply.text.slice(0, 160)}`);
}

async function told(broken) {
  put(first, MODULE, text(broken));
  const from = now();
  if (said(await side.toolCall("Edit", MODULE, first), broken)) return seconds(from);
  while (seconds(from) < 180) {
    await sleep(300);
    if (said(await side.toolCall("Read", MODULE, first), broken)) return seconds(from);
  }
  return null;
}
async function fail(v, k) {
  const from = now();
  await side.start(first);
  tell(v, k, "break: hook session start", side.took);
  tell(v, k, "break: until the failure is told, s", await told(true));
  tell(v, k, "break: from the start until it is told, s", seconds(from));
  tell(v, k, "break: repair until told, s", await told(false));
  kit.git(first, "checkout", "-q", "--", MODULE);
  await side.toolCall("Bash", "x", first);
  await sleep(8000);
}

setUp();
await kit.measure(async () => {
  more(3);
  const order = process.env.ORDER.split(" ");
  for (const v of [...new Set(order)]) {
    use268or270(v);
    const taken = await side.squeal(["import", results], { cwd: first, ms: 600_000 });
    if (taken.code !== 0) kit.wrong("import", taken.text);
    console.log(`set up ${v}`, taken.code, taken.text.slice(0, 200));
    await begin(first);
    await listed(first);
    for (const cwd of trees.slice(1)) {
      await side.start(cwd);
      await begin(cwd);
    }
    await Promise.all(trees.map(listed));
    let last = kit.meter.seconds();
    for (let n = 0, calm = 0; n < 60 && calm < 3; n++) {
      await sleep(3000);
      const next = kit.meter.seconds();
      calm = next - last < 0.15 ? calm + 1 : 0;
      last = next;
    }
    await stopAll();
  }
  for (const [k, v] of order.entries()) {
    use268or270(v);
    for (const scene of [four, ask, fail]) {
      await scene(v, k + 1);
      await stopAll();
    }
  }
});
if (!kit.record.finished) process.exitCode = 1;
