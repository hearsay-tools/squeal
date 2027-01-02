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
  for (const cwd of began) {
    await side.start(cwd);
    await side.squeal(["start"], { cwd });
  }
  for (const cwd of began) await listed(cwd);
  const at = seconds(from);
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

/** An edit as an agent makes it, and the wait for the one test of it. The file itself is an input of all the tests that read the sources. */
async function broke(broken) {
  const said = (reply) => (broken ? /FAIL/ : /recovered|PASS/).test(reply);
  put(first, MODULE, text(broken));
  const began = now();
  const hook = (kind, path) => side.toolCall(kind, path, first);
  let told = said(await hook("Edit", MODULE)) ? now() - began : null;
  const watch = (async () => {
    while (told === null && now() - began < 120_000) {
      await sleep(250);
      if (said(await hook("Read", MODULE))) told ??= now() - began;
    }
  })();
  let reply;
  do {
    reply = await side.status(first, ["--wait", "120000", TEST]);
  } while (reply.code === 3 && now() - began < 120_000);
  const ms = now() - began;
  await watch;
  return { ok: reply.code === (broken ? 1 : 0), exit: reply.code, outcome: reply.text.slice(0, 300).replaceAll("\n", " / "), ms, told };
}

/** What a person waits for after a restart: the first hooks, `start`, `status`, all results, and an edit. */
async function felt(name, rounds) {
  const cell = (what, ms) => kit.cell(`${name} | ${what}`, ms);
  const shown = async (cwd) => {
    const { json } = await side.status(cwd);
    return json?.testFileCounts?.current ?? 0;
  };
  await kit.quiet(first, 300_000);
  const all = Math.max(1, (await shown(first)) - 5);
  kit.note(`${name}: ${all + 5} current results at rest`);
  for (let n = 0; n < rounds; n++) {
    await stopAll();
    let from = now();
    await side.start(first);
    cell("1 session start, ms", side.took);
    await side.prompt(first);
    cell("2 a prompt right after it, ms", side.took);
    const others = trees.slice(1).map((cwd) => side.squeal(["start"], { cwd }));
    const started = await side.squeal(["start"], { cwd: first });
    cell("3 squeal start beside it, ms", started.ms);
    const status = await side.squeal(["status"], { cwd: first });
    cell("4 the first status, ms", status.ms);
    if (n === 0) kit.note(`${name}: first status: ${status.text.slice(0, 500).replaceAll("\n", " / ")}`);
    const counts = [await shown(first)];
    while (counts.at(-1) < all && seconds(from) < 60) {
      await sleep(200);
      counts.push(await shown(first));
    }
    cell("5 from the session start until status has all results, s", seconds(from));
    kit.note(`${name}: current results in each status: ${[...new Set(counts)].join(", ")}`);
    await Promise.all(others);
    await kit.quiet(first, 120_000);

    await stopAll();
    from = now();
    await side.start(first);
    const again = trees.map((cwd) => side.squeal(["start"], { cwd }));
    for (const broken of [true, false]) {
      const edit = await broke(broken);
      const what = broken ? "6 a break at once" : "7 its fix";
      if (!edit.ok) kit.wrong(`${name}: ${what}`, `${edit.exit} ${edit.outcome}`);
      cell(`${what}, until its result, ms`, edit.ms);
      if (edit.told !== null) cell(`${what}, until the agent is told, ms`, edit.told);
      if (broken) cell("8 from the session start until the result of the break, s", seconds(from));
    }
    await Promise.all(again);
    await kit.quiet(first, 120_000);
  }
}

setUp();
await kit.measure(async () => {
  const taken = await side.squeal(["import", results], { cwd: first, ms: 600_000 });
  if (taken.code !== 0) kit.wrong("import", taken.text);
  await side.squeal(["start"], { cwd: first });
  await listed(first);
  await sleep(10_000);
  await stopAll();
  if (process.env.FELT) {
    await felt("one worktree", 3);
    more(3);
    for (const cwd of trees) await side.squeal(["start"], { cwd });
    for (const cwd of trees) await listed(cwd);
    for (const cwd of trees) await kit.quiet(cwd, 300_000);
    await felt("four worktrees", 3);
    return;
  }
  await scene("1 a new daemon, one known worktree", trees, false);
  await stopAll();
  more(3);
  await scene("2 a new daemon, one known and three new worktrees, with hooks", trees, true);
  await stopAll();
  await scene("3 a new daemon, four known worktrees", trees, false);
  await scene("4 one new worktree, the daemon is up", more(1), false);
  await scene("5 one more", more(1), false);
  await stopAll();
});
if (!kit.record.finished) process.exitCode = 1;
