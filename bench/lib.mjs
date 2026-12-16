// Shared helpers for the benchmark scripts. No dependencies beyond Node.
import { execFile, spawn } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

/** Runs a command, returns { ms, code, stdout, stderr }. Never throws on a non-zero exit. */
export function timed(cmd, args, { input, env, cwd, timeoutMs = 900_000 } = {}) {
  return new Promise((resolve) => {
    const t0 = performance.now();
    const child = execFile(
      cmd,
      args,
      { env, cwd, timeout: timeoutMs, maxBuffer: 64 * 1024 * 1024, encoding: "utf8" },
      (error, stdout, stderr) => {
        resolve({
          ms: performance.now() - t0,
          code: error ? (typeof error.code === "number" ? error.code : -1) : 0,
          killed: Boolean(error?.killed),
          stdout,
          stderr,
        });
      },
    );
    if (input !== undefined) child.stdin.end(input);
  });
}

/**
 * The bench project's test dependencies, pinned exactly. Vite is a peer of Vitest; without its
 * own pin a fresh install takes the newest one, so an upstream release changed the benchmark
 * between two runs of the same refs (Vite 8.4.0, 2026-11-26, research/bench-provider.md).
 * Squeal 0.1.641 and older fail correctness on Vite 8.4.0, as they should.
 */
export const BENCH_DEPS = { vitest: "5.0.3", vite: "8.4.0", "@vitest/coverage-v8": "5.0.3" };

export function assertSupported(c) {
  if (
    /^(age-store|store-|churn|ff)/.test(c.name) ||
    Number(c["age-rounds"] ?? c.ageRounds) > 0 ||
    c.churn ||
    (c.ff && c.ff !== "none")
  )
    throw Error(`unsupported cell for Rust: ${c.name}`);
}
export function dependencies(profile = "default") {
  if (profile === "oxlint") return { ...BENCH_DEPS, oxlint: "1.90.0" };
  if (profile !== "default") throw Error(`unknown profile ${profile}`);
  return BENCH_DEPS;
}

/** The versions of BENCH_DEPS a project installed, read from its node_modules; null when missing. */
export function installedVersions(dir, profile) {
  return Object.fromEntries(
    Object.keys(dependencies(profile)).map((name) => {
      const file = join(dir, "node_modules", name, "package.json");
      return [name, existsSync(file) ? JSON.parse(readFileSync(file, "utf8")).version : null];
    }),
  );
}

/** Starts a detached background process; returns the ChildProcess. */
export function background(cmd, args, opts = {}) {
  return spawn(cmd, args, { stdio: "ignore", ...opts });
}

export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** Mulberry32: a small seeded PRNG, so every run edits the same files in the same order. */
export function rng(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

export function quantile(values, q) {
  // Infinity stays in: a timed-out wait counts as slower than every other value.
  const v = values.filter((x) => typeof x === "number" && !Number.isNaN(x)).sort((a, b) => a - b);
  if (v.length === 0) return null;
  const pos = (v.length - 1) * q;
  const lo = Math.floor(pos);
  const hi = Math.ceil(pos);
  if (lo === hi) return v[lo];
  if (v[hi] === Number.POSITIVE_INFINITY) return Number.POSITIVE_INFINITY;
  return v[lo] + (v[hi] - v[lo]) * (pos - lo);
}

import { allPids, owners, procStat, role } from "./processes.mjs";

export { procStat };
export function daemonPids(scope) {
  return new Map(
    owners(scope)
      .filter((p) => role(p, scope) === "daemon")
      .map((p) => [p.argv[p.argv.indexOf("daemon") + 1], p.pid]),
  );
}

/** RSS of `root` and all its live descendants, in bytes. */
export function treeRss(root, pids = allPids()) {
  const children = new Map();
  const stats = new Map();
  for (const pid of pids) {
    const s = procStat(pid);
    if (!s) continue;
    stats.set(pid, s);
    if (!children.has(s.ppid)) children.set(s.ppid, []);
    children.get(s.ppid).push(pid);
  }
  let total = 0;
  const stack = [root];
  while (stack.length) {
    const p = stack.pop();
    const s = stats.get(p);
    if (s) total += s.rssBytes;
    for (const c of children.get(p) ?? []) stack.push(c);
  }
  return total;
}

/** Busy and total jiffies from /proc/stat, for whole-machine CPU use. */
export function cpuJiffies() {
  const line = readFileSync("/proc/stat", "utf8")
    .split("\n")[0]
    .trim()
    .split(/\s+/)
    .slice(1)
    .map(Number);
  const idle = line[3] + line[4];
  const total = line.reduce((a, b) => a + b, 0);
  return { busy: total - idle, total };
}

/** Store process pids (spec 021 D22): cmdline `... squeal.mjs store-process <commonDir> --store <name>`. */
export function storeProcessPids(scope) {
  return new Map(
    owners(scope)
      .filter((p) => role(p, scope) === "store")
      .map((p) => [p.pid, p.startTicks]),
  );
}

/**
 * CPU seconds of every store process seen so far, as a running total: a store
 * process exits a few minutes after its last client, so its CPU is read while
 * it lives and kept after it ends. Call `sample()` often (the cell does every second).
 */
export function storeProcessMeter(scope) {
  const last = new Map();
  return {
    sample() {
      let rss = 0;
      for (const [pid, start] of storeProcessPids(scope)) {
        const s = procStat(pid);
        if (s?.startTicks !== start) continue;
        last.set(`${pid}:${start}`, s.ownCpuS);
        rss += s.rssBytes;
      }
      return rss;
    },
    cpuS: () => [...last.values()].reduce((a, b) => a + b, 0),
    pids: () => [...last.keys()],
  };
}

/** The store process's own numbers from its log (`logs/store-*.log`, spec 021 D22.6). */
export function storeProcessLog(text) {
  const stats = { written: 0, failed: 0, queueWaitMaxMs: 0, busyMs: 0, stops: 0, failedLines: 0 };
  const re = /(\d+) written, (\d+) failed, queue wait p50 \d+ ms max (\d+) ms, busy (\d+) ms/g;
  for (const m of text.matchAll(re)) {
    stats.written += Number(m[1]);
    stats.failed += Number(m[2]);
    stats.queueWaitMaxMs = Math.max(stats.queueWaitMaxMs, Number(m[3]));
    stats.busyMs += Number(m[4]);
  }
  stats.stops = (text.match(/store process: stopping/g) ?? []).length;
  stats.failedLines = (text.match(/store process: a batch of \S+ failed/g) ?? []).length;
  return stats;
}

/** The daemons' side (relay-counts.ts): `code store: last minute: N batches through the store process, D written here (...), F failed`. */
export function relayLog(text) {
  const stats = { sent: 0, direct: 0, failed: 0 };
  const re =
    /code store: last minute: (\d+) batches through the store process, (\d+) written here[^,]*(?:\([^)]*\))?, (\d+) failed/g;
  for (const m of text.matchAll(re)) {
    stats.sent += Number(m[1]);
    stats.direct += Number(m[2]);
    stats.failed += Number(m[3]);
  }
  return stats;
}

/** Runs a command and samples its process tree's RSS every 100 ms: { ms, code, peakRssBytes, stdout }. */
export function timedPeak(cmd, args, { env, cwd, timeoutMs = 600_000 } = {}) {
  return new Promise((resolve) => {
    const t0 = performance.now();
    let peak = null;
    let stdout = "";
    const child = spawn(cmd, args, { env, cwd, stdio: ["ignore", "pipe", "ignore"] });
    child.stdout.on("data", (d) => {
      if (stdout.length < 64 * 2 ** 20) stdout += d;
    });
    const tick = setInterval(() => {
      const rss = treeRss(child.pid);
      if (rss) peak = Math.max(peak ?? 0, rss);
    }, 100);
    const kill = setTimeout(() => child.kill("SIGKILL"), timeoutMs);
    child.on("error", (error) => {
      stdout += error.message;
    });
    child.on("close", (code) => {
      clearInterval(tick);
      clearTimeout(kill);
      resolve({ ms: performance.now() - t0, code, peakRssBytes: peak, stdout });
    });
  });
}

/** Lock holds the logs name (`... write lock held N ms ...`, only those over 250 ms are logged). */
export function longWriteHolds(text) {
  return [...text.matchAll(/write lock held (\d+) ms/g)].map((m) => Number(m[1]));
}

/**
 * What a daemon's `status --json` still waits for before its start-up baseline is done, or null:
 * "status" (none read), "daemon" (not alive yet: status read the store alone, so its zero counts
 * mean nothing, review 0.1.626 wt-3), "listing", "checks", "testFiles", "code" (files not counted,
 * or the code store not made yet: `files` 0 in a project with test files) or "lint" (pending,
 * less what waits for a pause or a manual run). A field an older Squeal version does not print
 * does not hold the wait (rows 025-08, 025-13).
 */
export function baselineWaitingFor(status) {
  if (!status || typeof status !== "object") return "status";
  if (status.daemon && status.daemon.state !== "alive") return "daemon";
  if (status.testFilesListed === false) return "listing";
  if ((status.counts?.pending ?? 0) !== 0) return "checks";
  if ((status.testFilesWithoutChecks?.pending ?? 0) !== 0) return "testFiles";
  if (codeWaiting(status)) return "code";
  if (lintWaiting(status.lint)) return "lint";
  return null;
}

/** The code store has files to count, or has none yet in a project with test files. */
function codeWaiting({ code, testFileCounts }) {
  if (!code) return false;
  if ((code.pending ?? 0) !== 0) return true;
  const testFiles = Object.values(testFileCounts ?? {}).reduce((a, n) => a + (n ?? 0), 0);
  return code.files === 0 && testFiles > 0;
}

/** Lint checks pending, less those a lint group holds for a pause or a manual run. */
function lintWaiting(lint) {
  if (!lint) return false;
  const held = (lint.awaitingRun ?? []).reduce((a, r) => a + (r.checks ?? 0), 0);
  return (lint.pending ?? 0) - (lint.awaitingPause ?? 0) - held > 0;
}

/** Whether `baselineWaitingFor(status)` waits for nothing. */
export function baselineSettled(status) {
  return baselineWaitingFor(status) === null;
}

/**
 * Polls `read(root)` (a parsed `status --json`, or null) for each root until `baselineSettled`,
 * or until `timeoutMs` from the first poll. Roots wait one after the other; the deadline is shared.
 * Returns one { ms, settled, polls, waitingFor, code } per root, in order: `waitingFor` is what
 * the last poll still waited for (null when settled), `code` its code store counts
 * ({ files, pending }, null when that status has none).
 */
export async function waitForBaselines(
  roots,
  read,
  { timeoutMs = 300_000, pollMs = 1000, now = () => performance.now(), wait = sleep } = {},
) {
  const t0 = now();
  const out = [];
  for (const root of roots) {
    const r0 = now();
    let polls = 0;
    let status = null;
    let waitingFor = null;
    for (;;) {
      polls++;
      status = await read(root);
      waitingFor = baselineWaitingFor(status);
      if (waitingFor === null || now() - t0 >= timeoutMs) break;
      await wait(pollMs);
    }
    const code = status?.code ? { files: status.code.files, pending: status.code.pending } : null;
    out.push({ ms: now() - r0, settled: waitingFor === null, polls, waitingFor, code });
  }
  return out;
}

/**
 * Waits until `cpuS()` (CPU seconds used so far, as `storeProcessMeter().cpuS`) grows by under
 * `maxPct` percent of one core over `windowMs`, or until `timeoutMs`. Returns
 * { ms, settled, polls, lastPct }: `lastPct` is the last window's CPU percent.
 */
export async function waitForQuiet(
  cpuS,
  {
    windowMs = 2000,
    maxPct = 2,
    timeoutMs = 60_000,
    now = () => performance.now(),
    wait = sleep,
  } = {},
) {
  const t0 = now();
  let polls = 0;
  let lastPct = null;
  for (;;) {
    polls++;
    const a = cpuS();
    const w0 = now();
    await wait(windowMs);
    lastPct = (100 * (cpuS() - a)) / Math.max(0.001, (now() - w0) / 1000);
    if (lastPct < maxPct) return { ms: now() - t0, settled: true, polls, lastPct };
    if (now() - t0 >= timeoutMs) return { ms: now() - t0, settled: false, polls, lastPct };
  }
}

/**
 * Hook write waits from the daemon logs (spec 025 D9): each `long write wait: hook write waited
 * N ms` line, and the periodic `hook writes: N taken, queue wait p95 P ms max M ms` summaries.
 * `seen` is false when no such line exists, as with a Squeal version before D9.
 */
export function hookWriteWaitLog(text) {
  const longWaitsMs = [...text.matchAll(/long write wait: hook write waited (\d+) ms/g)].map((m) =>
    Number(m[1]),
  );
  const stats = { seen: longWaitsMs.length > 0, taken: 0, p95MaxMs: null, maxMs: null };
  const re = /hook writes: (\d+) taken, queue wait p95 (\d+) ms max (\d+) ms/g;
  for (const m of text.matchAll(re)) {
    stats.seen = true;
    stats.taken += Number(m[1]);
    stats.p95MaxMs = Math.max(stats.p95MaxMs ?? 0, Number(m[2]));
    stats.maxMs = Math.max(stats.maxMs ?? 0, Number(m[3]));
  }
  if (longWaitsMs.length > 0) stats.maxMs = Math.max(stats.maxMs ?? 0, ...longWaitsMs);
  return { ...stats, longWaitsMs };
}

/** Store writes that held the lock over 250 ms; not D9's `long write wait:` lines, which are no lock holds. */
export function longWriteCount(text) {
  return (text.match(/long write(?! wait)/gi) ?? []).length;
}

/**
 * Reads, and copies to `copyTo`, every daemon and store-process log in `logDir`: the store's
 * long writes and lock failures, the store process's log, the relay and D9's hook write waits.
 * The caller reads them after `squeal stop` (review 0.1.626 S2), so the shutdown summaries count.
 */
export function readDaemonLogs(logDir, copyTo) {
  let longWrites = 0;
  const holds = [];
  let lockFailures = 0;
  let storeLog = "";
  let relay = "";
  mkdirSync(copyTo, { recursive: true });
  if (existsSync(logDir)) {
    for (const f of readdirSync(logDir)) {
      const text = readFileSync(join(logDir, f), "utf8");
      longWrites += longWriteCount(text);
      holds.push(...longWriteHolds(text));
      lockFailures += (text.match(/SQLITE_BUSY|database is locked/gi) ?? []).length;
      if (f.startsWith("store-")) storeLog += text;
      else relay += text;
      cpSync(join(logDir, f), join(copyTo, f));
    }
  }
  return {
    store: { longWrites, lockFailures, longWriteHoldsMs: holds },
    storeProcess: { ...storeProcessLog(storeLog), relay: relayLog(relay) },
    // Spec 025 D9: how long hook writes waited for the daemon's main thread; seen false before D9.
    hookWriteWait: hookWriteWaitLog(relay),
  };
}

/**
 * The CLI as agents run it: `[cmd, ...prefix]`, the plugin's bin/squeal (D7's startup) when it
 * has one, else `node` on its bundle. A Squeal command is `cmd` with `[...prefix, ...args]`.
 */
export function squealCommand(plugin, node) {
  const launcher = join(plugin, "bin/squeal");
  return existsSync(launcher)
    ? [launcher]
    : [node, "--disable-warning=ExperimentalWarning", join(plugin, "dist/cli/squeal.mjs")];
}

/**
 * Spec 018's three CI steps as `{ record, export, import }`, each `[cmd, args]` through the
 * CLI `[cmd, ...prefix]` (review 0.1.631 B3: the record ran `node` with an empty prefix).
 */
export function ciImportCommands([cmd, ...prefix], { parts, file, vitest }) {
  return {
    record: [cmd, [...prefix, "ci", "record", "--out", parts, "--", vitest, "run"]],
    export: [cmd, [...prefix, "ci", "export", "--parts", parts, "--out", file]],
    import: [cmd, [...prefix, "import", file]],
  };
}
