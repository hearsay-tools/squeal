// PROBE BRANCH ONLY (032-706): prompt and Stop without news, and right after a start with three worktrees more.
// node start.mjs <arm> <install> <out.json>, made from pair.mjs for 032-1413. PERF=1 records a profile of each scene.
import { execFileSync, spawn } from "node:child_process";
import { appendFileSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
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

/** One scene: `began` worktrees start, then the daemon works until it is calm. */
async function scene(name, began, withHooks) {
  const n = name[0];
  const logs = join(state, "logs");
  let perf = null;
  if (process.env.PERF?.includes(n)) {
    const args = ["perf", "record", "-q", "-a", "-k", "CLOCK_MONOTONIC", "-F", "299", "-g", "-o", `${out}.${n}.perf`];
    perf = spawn("sudo", args, { stdio: "ignore" });
    await sleep(2000);
  }
  mark(n, "start");
  const from = now();
  const told = [];
  for (const cwd of began) {
    await side.start(cwd);
    await side.squeal(["start"], { cwd });
    told.push(seconds(from).toFixed(1));
  }
  const each = began.map(async (cwd) => {
    await listed(cwd);
    return seconds(from).toFixed(1);
  });
  const lists = await Promise.all(each);
  const at = seconds(from);
  kit.note(`PAIR ${n} started ${told.join(" ")} listed ${lists.join(" ")}`);
  mark(n, "listed");
  if (withHooks) await hooks(name);
  mark(n, "hooks");
  let last = spent();
  for (let k = 0, calm = 0; k < 160 && calm < 3; k++) {
    await sleep(3000);
    const next = spent();
    calm = next && last && next.whole - last.whole < 0.15 ? calm + 1 : 0;
    last = next;
    if (k % 5 === 0) mark(n, "on the way");
  }
  mark(n, "calm");
  for (const [id, r] of roots) kit.note(`${n}: process ${id}: ${r.whole.toFixed(1)} + ${r.children.toFixed(1)} s, ${r.line}`);
  if (perf) {
    execFileSync("sudo", ["pkill", "-INT", "perf"]);
    await new Promise((end) => perf.on("close", end));
  }
  kit.note(`${name}: listed after ${at.toFixed(1)} s, calm after ${seconds(from).toFixed(1)} s`);
  about(name);
  if (!existsSync(logs)) return;
  const text = readdirSync(logs).map((f) => readFileSync(join(logs, f), "utf8")).join("");
  writeFileSync(`${out}.${n}.daemon.log`, text);
}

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

setUp();
await kit.measure(async () => {
  const taken = await side.squeal(["import", results], { cwd: first, ms: 600_000 });
  if (taken.code !== 0) kit.wrong("import", taken.text);
  await side.squeal(["start"], { cwd: first });
  await listed(first);
  await sleep(10_000);
  await stopAll();
  const added = more(3);
  await side.squeal(["start"], { cwd: first });
  for (const cwd of added) {
    await side.start(cwd);
    await side.squeal(["start"], { cwd });
  }
  for (const cwd of trees) await listed(cwd);
  await sleep(45_000);
  await stopAll();
  // The other version takes its turns beside this one, never at the same time.
  const turn = (name) => join(process.env.TURNS, `${arm}.${name}`);
  writeFileSync(turn("ready"), "");
  for (;;) {
    await sleep(500);
    if (existsSync(turn("end"))) break;
    const n = "12345678".split("").find((k) => existsSync(turn(k)) && !existsSync(turn(`${k}.done`)));
    if (!n) continue;
    await scene(`${n} a new daemon, four known worktrees`, trees, false);
    await stopAll();
    writeFileSync(turn(`${n}.done`), "");
  }
});
if (!kit.record.finished) process.exitCode = 1;
