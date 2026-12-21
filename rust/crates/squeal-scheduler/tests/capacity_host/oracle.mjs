// 032-359 oracle: replays scenarios.json against the real TypeScript permit
// pool (src/core/capacity at squeal--v0.1.812, unchanged since) and prints
// what each step observed. Run from the repository root:
//   node --import tsx rust/crates/squeal-scheduler/tests/capacity_host/oracle.mjs
// It writes only under a fresh private temporary directory and removes it.
import { createHash } from "node:crypto";
import fs from "node:fs";
import { syncBuiltinESMExports } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";

const here = new URL(".", import.meta.url).pathname;
const BASE = 1_800_000_000_000;
let clock = BASE;
let current = null;

// Every renamed mark gets the scenario's clock as its mtime, as the Rust
// replay states it, so freshness compares the same wall clock.
const rename = fs.renameSync;
fs.renameSync = (from, to) => {
  rename(from, to);
  fs.utimesSync(to, new Date(clock), new Date(clock));
};
syncBuiltinESMExports();
// The refresh timer fires only on an explicit `tick` step.
const timers = new Set();
globalThis.setInterval = (fn) => {
  const t = { fn, pool: current, unref() {} };
  timers.add(t);
  return t;
};
globalThis.clearInterval = (t) => timers.delete(t);

const { createPermitPool } = await import("../../../../../src/core/capacity/pool.ts");
const { takePermit } = await import("../../../../../src/core/slow/slot.ts");

const hash16 = (s) => createHash("sha256").update(s).digest("hex").slice(0, 16);

function source(queue, counts, key) {
  return () => {
    counts[key]++;
    return queue.length > 0 ? queue.shift() : null;
  };
}

function run(s, dir) {
  fs.mkdirSync(dir, { mode: 0o700 });
  clock = BASE;
  const slots = Math.max(...s.pools.map((p) => p.hostSlots));
  const foreign = new Map();
  const pools = s.pools.map((p, i) => {
    const counts = { tree: 0, host: 0, reset: 0 };
    const queues = { tree: [], host: [] };
    const lines = [];
    current = i;
    const pool = createPermitPool({
      dir,
      owner: { pid: process.pid, worktreeId: p.id },
      now: () => clock,
      hostSlots: p.hostSlots,
      cpus: p.cpus,
      backgroundShare: p.share,
      ...(p.project === null ? {} : { project: p.project }),
      ...(p.log ? { log: (line) => lines.push(line) } : {}),
      cores: p.tree
        ? { read: source(queues.tree, counts, "tree"), reset: () => counts.reset++ }
        : null,
      host: p.host ? { read: source(queues.host, counts, "host") } : null,
    });
    return { pool, counts, queues, lines, leases: [], edits: [], id: p.id };
  });
  const steps = [];
  const world = { dir, foreign };
  for (const step of s.steps) {
    clock = BASE + step.at;
    current = step.pool ?? 0;
    const handle = STEPS[step.do];
    if (handle === undefined) throw new Error(`unknown step ${step.do}`);
    const result = handle(pools[step.pool ?? 0], step, world) ?? null;
    steps.push(observe(dir, slots, pools, result));
  }
  for (const p of pools) p.pool.close();
  for (const db of foreign.values()) db.close();
  return steps;
}

const markFile = (dir, step) => join(dir, step.file ?? `pool.mark.${hash16(step.id)}`);

function acquire(p, step, { dir }) {
  const blocker = join(dir, `pool.mark.${hash16(p.id)}.tmp`);
  if (step.failWrite) fs.mkdirSync(blocker);
  try {
    const lease = p.pool.acquire(step.want, step.lane, step.least, step.kind);
    if (lease !== null) p.leases.push(lease);
    return lease === null ? 0 : lease.grant;
  } catch {
    return "error";
  } finally {
    if (step.failWrite) fs.rmdirSync(blocker);
  }
}

// A step naming a lease the pool never granted observes "no lease".
function lease(p, step, act) {
  const held = p.leases[step.lease];
  if (held === undefined) return "no lease";
  act(held);
}

const STEPS = {
  readings(p, step) {
    p.queues.tree.push(...(step.tree ?? []));
    p.queues.host.push(...(step.host ?? []));
  },
  mark(_p, step, { dir }) {
    const path = markFile(dir, step);
    fs.writeFileSync(path, step.text);
    const at = new Date(clock - (step.age ?? 0));
    fs.utimesSync(path, at, at);
  },
  unmark: (_p, step, { dir }) => fs.rmSync(markFile(dir, step), { force: true }),
  hold(_p, step, { dir, foreign }) {
    const db = takePermit(join(dir, `pool.${step.index}.lock`), { pid: 1, worktreeId: "x" });
    if (db === null) throw new Error(`permit ${step.index} is held`);
    foreign.set(step.index, db);
  },
  free(_p, step, { foreign }) {
    foreign.get(step.index).close();
    foreign.delete(step.index);
  },
  acquire,
  offer: (p, step) => p.pool.offer(step.want, step.lane, step.kind),
  shrink: (p, step) => lease(p, step, (l) => l.shrinkTo(step.workers)),
  release: (p, step) => lease(p, step, (l) => l.release()),
  running: (p, step) => void p.edits.push(p.pool.running(step.workers)),
  end: (p, step) => p.edits[step.edit](),
  expect: (p, step) => p.pool.expectBacklog(step.files),
  tick(_p, step) {
    for (const t of [...timers]) if (t.pool === (step.pool ?? 0)) t.fn();
  },
  close: (p) => p.pool.close(),
};

function observe(dir, slots, pools, result) {
  const held = [];
  for (let i = 0; i < slots; i++) {
    const db = takePermit(join(dir, `pool.${i}.lock`), { pid: 2, worktreeId: "probe" });
    if (db === null) held.push(i);
    else db.close();
  }
  return {
    result,
    held,
    pools: pools.map((p) => {
      const path = join(dir, `pool.mark.${hash16(p.id)}`);
      const mark = fs.existsSync(path) ? fs.readFileSync(path, "utf8").trim() : null;
      const lines = p.lines.splice(0);
      return {
        mark,
        gate: p.pool.gate(),
        refusal: p.pool.refusal(),
        ticking: [...timers].some((t) => t.pool === pools.indexOf(p)),
        reads: [p.counts.tree, p.counts.host, p.counts.reset],
        log: lines,
      };
    }),
  };
}

// Last, so every declaration above is initialised.
const scenarios = JSON.parse(fs.readFileSync(join(here, "scenarios.json"), "utf8"));
const out = {};
const root = fs.mkdtempSync(join(tmpdir(), "squeal-359-"));
try {
  for (const s of scenarios) out[s.name] = run(s, join(root, s.name));
} finally {
  fs.rmSync(root, { recursive: true, force: true });
}
process.stdout.write(`${JSON.stringify(out, null, 1)}\n`);
