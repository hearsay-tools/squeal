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



/** Every version uses the same worktree. Each has a store of its own, which takes its place while it runs. */
const aside = (v) => join(process.env.STORES, v);
let present = null;
function take(v) {
  side.name = v === "stable" ? "stable" : "beta";
  if (present === v) return;
  if (present && existsSync(state)) renameSync(state, aside(present));
  if (existsSync(aside(v))) renameSync(aside(v), state);
  rmSync(install, { force: true });
  symlinkSync(join(process.env.VERSIONS, v), install);
  present = v;
}

const folder = `${out}.answers`;
mkdirSync(folder, { recursive: true });
const WAIT = ["status", "--wait", "120000"];

/** What the store holds for a test file at this moment. */
function stored(path) {
  try {
    return use((db) => {
      const key = db.prepare("SELECT k.* FROM test_file_keys k JOIN worktrees w ON w.id = k.worktree_id WHERE w.root = ? AND k.path = ?").all(first, path);
      const results = db.prepare("SELECT r.* FROM results r JOIN checks c ON c.id = r.check_id WHERE c.test_path = ? ORDER BY r.recorded_at DESC LIMIT 3").all(path);
      return JSON.stringify({ key, results }, (_, v) => (v instanceof Uint8Array ? Buffer.from(v).toString("hex").slice(0, 16) : v)).slice(0, 1500);
    });
  } catch (error) {
    return `not read: ${error.message}`;
  }
}

function groups(json) {
  const by = new Map();
  for (const f of json?.selection?.testFiles ?? []) {
    const name = `${f.state} | ${f.phase ?? "-"} | ${f.reason ?? "no reason"}`.slice(0, 400);
    const of = by.get(name) ?? [];
    of.push(f.testPath ?? f.path);
    by.set(name, of);
  }
  return [...by].map(([name, of]) => `${of.length} x ${name}: ${of.slice(0, 4).join(", ")}`);
}

let n = 0;
async function asks(v, k, when, path, kind) {
  const json = kind === "json";
  const reply = await side.squeal([...WAIT, path, ...(json ? ["--json"] : [])], { cwd: first, ms: 150_000 });
  const name = `${String(++n).padStart(2, "0")}-${v}-${k}-${when}-${kind}-${path.split("/").pop()}`;
  writeFileSync(join(folder, name), reply.text);
  console.log(`\n##### ${v} restart ${k}, ${when}, ${kind}, ${path}: code ${reply.code} after ${(side.took / 1000).toFixed(1)} s`);
  if (!json) return console.log(reply.text.slice(0, 2600));
  try {
    const all = JSON.parse(reply.out);
    const { testFiles, ...rest } = all.selection ?? {};
    console.log("wait", JSON.stringify(all.wait ?? null).slice(0, 700));
    console.log("selection", JSON.stringify(rest).slice(0, 900));
    console.log("counts", JSON.stringify(all.testFileCounts), JSON.stringify(all.testFilesByPhase), "not confirmed", all.unconfirmedImports);
    for (const line of groups(all)) console.log("  ", line);
  } catch (error) {
    console.log("no JSON", error.message, reply.text.slice(0, 600));
  }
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

async function calm() {
  let last = kit.meter.seconds();
  for (let i = 0, quietly = 0; i < 60 && quietly < 3; i++) {
    await sleep(3000);
    const next = kit.meter.seconds();
    quietly = next - last < 0.15 ? quietly + 1 : 0;
    last = next;
  }
}

/** An imported test file whose only inputs are ordinary imports. */
const KNOWN = process.env.KNOWN;


const up = async (v) => {
  const begun = await side.squeal(["start"], { cwd: first });
  console.log(`\n== start ${v}: code ${begun.code} after ${(side.took / 1000).toFixed(1)} s`);
};


/** Polls until every test file that the edit queued has a result. Nothing else has one in this store. */
async function until(from, limit) {
  const seen = [];
  let dropped = false;
  while (seconds(from) < limit) {
    const at = seconds(from);
    const { json } = await side.status(first);
    const c = json?.testFileCounts;
    const p = json?.testFilesByPhase ?? {};
    if (c) {
      if (c.pending > 0) dropped = true;
      seen.push({ at, current: dropped ? c.current : 0, running: p.running, queued: p.queued, pending: c.pending, stale: c.stale, open: json.unconfirmedImports ?? 0, listed: json.testFilesListed, cpu: kit.meter.seconds(), revision: json.revision });
      if (dropped && c.current >= 95 && c.pending === 0) break;
    }
    await sleep(2000);
  }
  return seen;
}

function say(v, k, what, seen, cpu) {
  const at = (n) => seen.find((x) => x.current >= n)?.at.toFixed(0) ?? "-";
  const last = seen.at(-1);
  const listing = seen.filter((x) => x.listed === false || x.open > 0).at(-1);
  console.log(`WIDE ${v} turn ${k} | ${what} | 1: ${at(1)} s, 50: ${at(50)} s, 90: ${at(90)} s, 100: ${at(100)} s | end ${last.at.toFixed(0)} s with ${last.current} current, ${last.pending} pending, ${last.stale} stale | lists open until ${listing ? listing.at.toFixed(0) : 0} s | processor ${(last.cpu - cpu).toFixed(0)} s`);
  let before = "";
  const steps = [];
  for (const x of seen) {
    const now = `${x.current}/${x.running}/${x.queued}${x.open ? ` open ${x.open}` : ""}${x.listed === false ? " listing" : ""}`;
    if (now !== before) steps.push(`${x.at.toFixed(0)}s ${now}`);
    before = now;
  }
  console.log("    current/running/queued:", steps.join("; "));
}

async function wide(v, k) {
  await up(v);
  await listed(first);
  await calm();
  const write = async (broken) => {
    put(first, MODULE, text(broken));
    const from = now();
    await side.toolCall("Edit", MODULE, first);
    return from;
  };
  // A: break, told, repaired at once, as in the run that raised the question.
  let cpu = kit.meter.seconds();
  const broken = await told(true);
  let from = now();
  const repaired = await told(false);
  say(v, k, `A repaired at once (break told after ${broken} s, repair after ${repaired} s)`, await until(from, 900), cpu);
  // B: each edit has all the time it needs.
  for (const what of [true, false]) {
    await calm();
    cpu = kit.meter.seconds();
    from = await write(what);
    say(v, k, what ? "B break alone" : "B its repair alone", await until(from, 900), cpu);
  }
  const logs = join(state, "logs");
  const lines = readdirSync(logs).filter((f) => f.startsWith("daemon-")).flatMap((f) => readFileSync(join(logs, f), "utf8").split("\n"));
  writeFileSync(`${out}.${v}-${k}.log`, lines.join("\n"));
}

setUp();
await kit.measure(async () => {
  for (const [k, v] of process.env.WIDE.split(" ").entries()) {
    take(v);
    if (!existsSync(state)) {
      const taken = await side.squeal(["import", results], { cwd: first, ms: 600_000 });
      console.log(`set up ${v}`, taken.code, taken.text);
    }
    await wide(v, k + 1);
    await stopAll();
  }
});
if (!kit.record.finished) process.exitCode = 1;
