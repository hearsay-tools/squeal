// The used-store cells (README, "The used-store cell"). One store is made once: the TS plugin,
// standing for stable, really runs the project in wt0, then used-store.mjs adds a history.
// Each leg starts on its own copy of that store at the same path, wt0 (known to the store)
// first, then wt1 (new to it). Unlike the other paired cells a failed step does not end
// the leg: the sessions still run, so a refused hook or a long lock shows in the report.
import { randomUUID } from "node:crypto";
import { cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { statusCommand } from "./bridge.mjs";
import { FAILED_BROAD_MS, USUAL_MS } from "./edit-limit.mjs";
import { snapshot } from "./evidence.mjs";
import { readDaemonLogs, sleep, timed } from "./lib.mjs";
import { watchLocks } from "./lock-watch.mjs";
import { finalProof } from "./lost-coverage.mjs";
import { sessions } from "./paired-sessions.mjs";
import { checkpoint, observe, quiet, settle, startRoot, verified } from "./paired-start.mjs";
import { endStores, summarizeMemory } from "./processes.mjs";
import { markPruned } from "./used-store.mjs";

/** Bounds for steps that read or rerun a large store; the scored limits stay as they are. */
export const LIMITS = {
  // A full run of 2,550 files on 4 vCPUs, if no stored result could be used.
  runMs: 1_800_000,
  settleMs: 900_000,
  quietMs: 300_000,
  firstMessageMs: 120_000,
  listedMs: 300_000,
  // visibility() reads 46,000 checks; five times a second would load the machine.
  pollMs: 2000,
  // Both worktrees rerun the whole project after the broad edit: 14 min for the TS plugin on
  // 2026-12-23. Its coverage records then follow for minutes more (settleMs).
  broadMs: 2_400_000,
  // The stable release held the store lock for 28 to 90 s after a broad edit, by the speed of
  // the sandbox. An edit past the usual 60 s is named, and may not be Rust's alone.
  editMs: 180_000,
  sessionMs: 5_400_000,
};

/**
 * How often the harness reads each process's memory. One pass reads the page tables of every
 * process of the clone: 65 ms of CPU for a Rust leg and 95 ms for a TS leg at this size, so the
 * other cells' 100 ms would take 0.4 to 0.9 of the 4 cores, and more from the larger backend.
 */
export const SAMPLE_MS = 500;

/** After a start that already failed, later steps only look for a result; they do not wait it out. */
const FAILED = {
  settleMs: 120_000,
  broadMs: FAILED_BROAD_MS,
  editMs: USUAL_MS,
  listedMs: 60_000,
};

/**
 * The daemons themselves. A child sampled between its fork and its exec still has the
 * daemon's command line and keeps that label; its end must not count as a lost daemon.
 */
export function daemonsOf(processes) {
  const daemons = processes.filter((p) => p.type === "daemon");
  return daemons.filter((p) => !daemons.some((d) => d.pid === p.parent));
}

/** Whether a hook's answer is a refusal, which reaches the agent instead of its news. */
export function refused(text) {
  return /unavailable|refused/i.test(text ?? "");
}

/** The made store at `made`, from the real run in wt0 and the generator. Returns made.json. */
export async function makeUsed(ctx, made, scale, oddNames = true) {
  const { cell, bridge, roots, dir, scope, meter } = ctx;
  const begin = Date.now();
  cell.sampleMs = SAMPLE_MS;
  cell.startup = [];
  ctx.limits = LIMITS;
  const sampler = setInterval(meter.sample, SAMPLE_MS);
  try {
    await startRoot(ctx, 0);
    await checkpoint(ctx);
    cell.baseline = verified(
      { ...ctx, roots: roots.slice(0, 1) },
      [cell.startup[0].status.revision],
      false,
    );
    const [stopped] = await bridge.stop(roots.slice(0, 1));
    if (stopped.code !== 0) throw Error(`stop: ${stopped.stderr}`);
    for (let i = 0; i < 300 && meter.alive().some((p) => p.type !== "foreground"); i++) {
      if (!meter.alive().some((p) => p.type === "daemon")) endStores(scope);
      await sleep(100);
      meter.sample();
    }
    if (meter.alive().some((p) => p.type !== "foreground"))
      throw Error("the making daemon did not exit");
  } finally {
    clearInterval(sampler);
  }
  // The leg's own logs count its lock holds; the maker's would be counted with them.
  rmSync(join(dir, "logs"), { recursive: true, force: true });
  const ran = Date.now() - begin;
  const r = await timed(
    process.execPath,
    [
      "--disable-warning=ExperimentalWarning",
      join(import.meta.dirname, "used-store.mjs"),
      dir,
      roots[0],
      "--scale",
      scale,
      ...(oddNames ? [] : ["--no-odd-names"]),
    ],
    { timeoutMs: 3_600_000 },
  );
  if (r.code !== 0) throw Error(`used-store: ${r.stderr}`);
  rmSync(made, { recursive: true, force: true });
  mkdirSync(dirname(made), { recursive: true });
  const moved = await timed("mv", [dir, made]);
  if (moved.code !== 0) throw Error(moved.stderr);
  const info = {
    realRunMs: ran,
    runAllMs: cell.phases.runAll.ms,
    history: JSON.parse(r.stdout),
    keysHash: cell.baseline[0].keysHash,
  };
  writeFileSync(join(made, "made.json"), `${JSON.stringify(info, null, 2)}\n`);
  return info;
}

/** Copies the made store to the leg's clone and reads its shape before anything starts. */
async function restore({ o, cell, dir }) {
  if (existsSync(dir)) throw Error("the leg's clone already has a store");
  const copied = await timed("cp", ["-a", "--reflink=auto", o.made, dir], { timeoutMs: 1_800_000 });
  if (copied.code !== 0) throw Error(`copy of the made store: ${copied.stderr}`);
  cell.used.made = JSON.parse(readFileSync(join(dir, "made.json"), "utf8"));
  rmSync(join(dir, "made.json"));
  markPruned(dir);
  cell.used.before = snapshot(dir);
}

/**
 * Asks for the start of one session about once a second until it gets Squeal's message: `ms`
 * from the start command's spawn, null when none came. The session stays open for the whole
 * leg, idle beside the scripted one.
 */
export async function firstMessage(
  { bridge, now },
  root,
  spawn,
  limitMs = LIMITS.firstMessageMs,
  wait = sleep,
) {
  const attempts = [];
  const id = randomUUID();
  for (;;) {
    const r = await bridge.sessionStart(root, id);
    attempts.push({
      ms: r.ms,
      code: r.code,
      text: r.text?.slice(0, 300) ?? null,
      stderr: r.stderr.slice(0, 300),
    });
    if (r.code === 0 && r.text?.includes("SQUEAL") && !refused(r.text))
      return { ms: now() - spawn, attempts };
    if (now() - spawn >= limitMs) return { ms: null, attempts };
    await wait(1000);
  }
}

/**
 * Waits until the backend says it has listed the worktree's test files: `ms` from the start
 * command's spawn, null when it never did. Beta.20 never finished a listing (032-546), which
 * hid what its save would have cost, so a report has to say it.
 */
export async function listed({ bridge, now }, root, spawn, limitMs, wait = sleep) {
  const deadline = now() + limitMs;
  for (;;) {
    let last;
    try {
      const { code, status } = await bridge.status(root);
      if (code === 0 && status.testFilesListed === true) return { ms: now() - spawn };
      last = `status exit ${code}, testFilesListed ${status.testFilesListed}`;
    } catch (error) {
      // A refused read is one try; the reason stays when no later one succeeds.
      last = error.message;
    }
    if (now() >= deadline) return { ms: null, last };
    await wait(1000);
  }
}

/** Runs the leg's steps in order. A step that throws is an error of the leg, not its end. */
export function stepper(errors, now = () => performance.now()) {
  const steps = [];
  return {
    steps,
    async run(name, fn) {
      const at = now();
      try {
        const value = await fn();
        steps.push({ name, ms: now() - at, ok: true });
        return value;
      } catch (error) {
        steps.push({ name, ms: now() - at, ok: false });
        errors.push(`${name}: ${error.message}`);
        return undefined;
      }
    },
  };
}

async function startOne(ctx, i, step) {
  const { cell, roots } = ctx;
  await step.run(`start wt${i}`, async () => {
    const started = await startRoot(ctx, i);
    if (i === 0) cell.phases.startMain = started;
    else cell.phases.startOthers.push(started);
  });
  await step.run(`first message wt${i}`, async () => {
    const first = await firstMessage(ctx, roots[i], cell.startup[i].spawn);
    cell.used.firstMessage[i] = first;
    if (first.ms === null) throw Error(`no session message in ${LIMITS.firstMessageMs / 1000} s`);
  });
  await step.run(`listing wt${i}`, async () => {
    const list = await listed(ctx, roots[i], cell.startup[i].spawn, ctx.limits.listedMs);
    cell.used.listed[i] = list;
    if (list.ms === null)
      throw Error(`test files not listed in ${ctx.limits.listedMs / 1000} s; last: ${list.last}`);
  });
}

async function startAll(ctx, step) {
  const { cell, roots } = ctx;
  const revisions = [];
  await startOne(ctx, 0, step);
  // The store holds a result for every file here; a backend that cannot use one reruns it.
  await step.run("full run wt0", async () => {
    await checkpoint(ctx);
    revisions[0] = cell.startup[0].status.revision;
  });
  if (revisions[0] === undefined) ctx.limits = { ...LIMITS, ...FAILED };
  else await step.run("quiet wt0", () => quiet(ctx));
  for (let i = 1; i < roots.length; i++) {
    await startOne(ctx, i, step);
    await step.run(`settle wt${i}`, async () => {
      revisions[i] = await settle(ctx, i);
    });
  }
  await step.run("quiet", async () => {
    cell.phases.storeQuiet = await quiet(ctx);
  });
  return revisions;
}

/**
 * The start-up proof of the other paired cells but for one rule: wt1 may have run a file
 * itself, where they require it to take every result from wt0. On a used store a rerun is
 * allowed and counted; a wrong or missing result, or keys that differ, is not.
 */
async function proveStart(ctx, revisions) {
  const { cell, meter } = ctx;
  cell.joinStats = await ctx.bridge.stats();
  meter.sample();
  cell.owners = daemonsOf(meter.alive());
  cell.baseline = verified(ctx, revisions, false);
  cell.used.reruns = cell.baseline.map((b) => ({ runs: b.executed, inherited: b.inherited }));
  for (const proof of cell.baseline)
    if (proof.keysHash !== cell.used.made.keysHash)
      throw Error("keys differ from the made store's");
}

/** Ends what a failed stop left, so the other leg can have the machine and the path. */
async function killOwned({ cell, meter }) {
  meter.sample();
  const left = meter.alive().filter((p) => p.type !== "foreground");
  for (const p of left) {
    try {
      process.kill(p.pid, "SIGKILL");
    } catch (error) {
      if (error.code !== "ESRCH") throw error;
    }
  }
  cell.used.killed = left.map((p) => ({ pid: p.pid, type: p.type }));
}
/** The daemon's logs in the results, and the TS ones counted, also when the stop failed. */
function keepLogs({ cell, dir, o }) {
  const logs = join(dir, "logs");
  if (cell.logs || !existsSync(logs)) return;
  if (cell.backend === "ts") cell.logs = readDaemonLogs(logs, join(o.out, "logs"));
  else cpSync(logs, join(o.out, "logs"), { recursive: true });
}

export async function measureUsed(ctx) {
  const { cell, meter, roots, dir, o } = ctx;
  ctx.limits = LIMITS;
  cell.sampleMs = SAMPLE_MS;
  cell.used = { firstMessage: [], listed: [] };
  cell.startup = [];
  cell.postStop = [];
  cell.phases.startOthers = [];
  const step = stepper(cell.errors, ctx.now);
  cell.used.steps = step.steps;
  if (process.env.PROBE_1037) return probe(ctx);
  if (process.env.PROBE_START) return probeStart(ctx, step);
  await restore(ctx);
  const locks = watchLocks(dir);
  const sampler = setInterval(meter.sample, SAMPLE_MS);
  const poll = setInterval(() => observe(ctx), LIMITS.pollMs);
  let revisions;
  try {
    const started = await startAll(ctx, step);
    clearInterval(poll);
    await step.run("start-up proof", () => proveStart(ctx, started));
    cell.owners ??= daemonsOf(meter.alive());
    if (cell.errors.length) ctx.limits = { ...LIMITS, ...FAILED };
    if (process.env.FORCE_ALL) await forceAll(ctx);
    await step.run("idle", async () => {
      const offset = meter.samples.length;
      const start = meter.cpu();
      await sleep(Number(o.idle));
      cell.idle = summarizeMemory(meter.samples.slice(offset), roots.length);
      cell.idle.cpuPct = ((meter.cpu() - start) * 100_000) / Number(o.idle);
      cell.before = await ctx.bridge.stats();
    });
    revisions = await step.run("sessions", () => sessions(ctx));
    // As in the other paired cells: a named wait need not wait for the coverage mapper.
    if (revisions)
      await step.run("final proof", () => finalProof(ctx, revisions, ctx.limits.settleMs));
    cell.peak = summarizeMemory(meter.samples, roots.length, true);
    cell.foregroundPeak = summarizeMemory(
      meter.samples.map((s) => ({ clone: s.byRole.foreground })),
      1,
      true,
    );
  } finally {
    clearInterval(poll);
    // For the report only: a daemon that failed inside still says how long it held the locks.
    cell.used.lastStats = await ctx.bridge.telemetry().catch((error) => ({ error: String(error) }));
    // The stop is watched too: a long hold there still blocks another process.
    await step.run("stop", () => ctx.close(ctx));
    if (!cell.closed) await step.run("kill", () => killOwned(ctx));
    await step.run("logs", () => keepLogs(ctx));
    clearInterval(sampler);
    cell.used.locks = await locks.stop().catch((error) => ({ error: String(error) }));
    if (cell.used.locks.error) cell.errors.push(`lock watch: ${cell.used.locks.error}`);
  }
  if (cell.closed)
    await step.run("closed store", () =>
      ctx.offlineImpact(ctx, cell.errors.length ? undefined : revisions),
    );
}

/** TEMPORARY (032-1037): the first start after the switch, from the disk and from memory. */
async function probe(ctx) {
  const { cell, meter, roots, dir, o } = ctx;
  const sampler = setInterval(meter.sample, SAMPLE_MS);
  const sh = (command) => timed("sh", ["-c", command], { timeoutMs: 600_000 });
  cell.probe = [];
  try {
    for (const [n, cache] of ["cold", "warm", "cold", "warm"].entries()) {
      rmSync(dir, { recursive: true, force: true });
      await restore(ctx);
      await sh("sync; echo 3 | sudo tee /proc/sys/vm/drop_caches");
      if (cache === "warm") await sh(`cat ${dir}/store.sqlite > /dev/null`);
      cell.startup = [];
      await startRoot(ctx, 0);
      const s = cell.startup[0];
      const round = { n, cache, startMs: s.returned - s.spawn };
      cell.startup = [cell.startup[0]];
      await startRoot(ctx, 1);
      round.secondMs = cell.startup[1].returned - cell.startup[1].spawn;
      cell.probe.push(round);
      console.log(`PROBE ${JSON.stringify(round)}`);
      for (const root of [roots[0], roots[1]]) await ctx.bridge.stop([root]);
      for (let i = 0; i < 300 && meter.alive().some((p) => p.type !== "foreground"); i++) {
        await sleep(100);
        meter.sample();
      }
      await killOwned(ctx);
      cpSync(join(dir, "logs"), join(o.out, `logs-${n}-${cache}`), { recursive: true });
    }
  } finally {
    clearInterval(sampler);
  }
}

/** KiB that all disks have read since the boot. */
function diskKiB() {
  const rows = readFileSync("/proc/diskstats", "utf8").trim().split("\n");
  const cols = rows.map((r) => r.trim().split(/\s+/)).filter((r) => /^(sd[a-z]+|nvme\d+n\d+)$/.test(r[2]));
  return cols.reduce((sum, r) => sum + Number(r[5]) / 2, 0);
}

/**
 * TEMPORARY (032-1054): an ordinary start, once by `squeal start` and once by the hook of a new
 * session, which starts the daemon itself. The store is switched and settled, the daemon has
 * ended. "cold": nothing in memory, as after a reboot. "hot": nothing was dropped. A traced round
 * writes each statement into a file and is no measure of the time.
 */
async function probeStart(ctx, step) {
  const { cell, meter, roots, dir, o } = ctx;
  const sampler = setInterval(meter.sample, SAMPLE_MS);
  const sh = (command) => timed("sh", ["-c", command], { timeoutMs: 600_000 });
  cell.probe = [];
  const ended = async () => {
    // As at the end of a computer's day. `squeal stop` leaves a mark, and no hook starts a daemon then.
    meter.sample();
    for (const p of meter.alive().filter((p) => p.type !== "foreground")) {
      try {
        process.kill(p.pid, "SIGTERM");
      } catch {}
    }
    for (let i = 0; i < 300 && meter.alive().some((p) => p.type !== "foreground"); i++) {
      await sleep(100);
      meter.sample();
    }
    const left = meter.alive().filter((p) => p.type !== "foreground").length;
    await killOwned(ctx);
    return left;
  };
  try {
    await restore(ctx);
    await startAll(ctx, step);
    const left = await ended();
    console.log(`SWITCHED ${JSON.stringify({ backend: cell.backend, left, errors: cell.errors })}`);
    const rounds = ["cold", "hot", "cold", "hot", "cold", "hot"].map((cache) => ({ by: "start", cache }));
    if (process.env.PROBE_START === "hook")
      rounds.splice(0, 9, ...["traced cold", "traced hot", "traced hot", "hot", "hot"].map((cache) => ({ by: "hook", cache })));
    const named = (await sh(`git -C ${roots[0]} ls-files '*.test.*' | head -1`)).stdout.trim();
    const command = async (...args) => {
      const [cmd, ...argv] = statusCommand(o, args);
      const r = await timed(cmd, argv, { cwd: roots[0], env: ctx.env });
      return { code: r.code, ms: r.ms, text: r.stdout.replaceAll(roots[0], "ROOT") };
    };
    for (const [n, { by, cache }] of rounds.entries()) {
      if (cache.endsWith("cold")) await sh("sync; echo 3 | sudo tee /proc/sys/vm/drop_caches");
      if (cache.startsWith("traced")) await sh("rm -f /tmp/sqltrace.log; touch /tmp/sqltrace.on");
      cell.startup = [];
      const round = { backend: cell.backend, n, by, cache };
      const before = diskKiB();
      if (by === "start") {
        const started = await startRoot(ctx, 0);
        const s = cell.startup[0];
        round.ms = s.returned - s.spawn;
        round.readKiB = diskKiB() - before;
        round.says = started.stdout.replaceAll(roots[0], "ROOT");
        round.status = await command();
        round.path = await command(named);
        round.json = await command("--json");
        round.code = await timed(statusCommand(o, [])[0], [...statusCommand(o, []).slice(1, -1), "code"], {
          cwd: roots[0],
          env: ctx.env,
        }).then((r) => ({ code: r.code, ms: r.ms, text: r.stdout.slice(0, 1500) }));
      } else {
        const r = await ctx.bridge.sessionStart(roots[0], `probe-${n}`);
        round.ms = r.ms;
        round.readKiB = diskKiB() - before;
        round.says = { code: r.code, text: r.text?.slice(0, 500), stderr: r.stderr.slice(0, 300) };
      }
      await sleep(8000);
      round.readKiBLater = diskKiB() - before;
      round.left = await ended();
      if (cache.startsWith("traced")) {
        const to = join(o.out, `trace-${by}-${cache.slice(7)}-${n}.log`);
        await sh(`rm -f /tmp/sqltrace.on; mv /tmp/sqltrace.log ${to}`);
      }
      cell.probe.push(round);
      console.log(`PROBE ${JSON.stringify(round, (k, v) => (k === "text" ? v.length : v))}`);
    }
  } finally {
    clearInterval(sampler);
    cpSync(join(dir, "logs"), join(o.out, "logs"), { recursive: true });
  }
}

/**
 * TEMPORARY (032-1050): a full run in each worktree, one after the other, before the edits, so
 * that every test has run once under this backend. What does not settle is named, and the
 * sessions keep their usual limits: the coverage records of a TS leg can stay behind.
 */
async function forceAll(ctx) {
  const { cell, roots, bridge, now } = ctx;
  cell.used.forced = [];
  const slow = { ...ctx, limits: { ...ctx.limits, settleMs: 1_800_000 } };
  for (const [i, root] of roots.entries()) {
    const begin = now();
    const ran = await bridge.force(root, 2_400_000);
    const row = { wt: i, code: ran.code, ranMs: now() - begin, out: ran.stdout?.slice(-600) };
    try {
      cell.baseline[i].revision = await settle(slow, i);
      await quiet(slow);
    } catch (error) {
      row.unsettled = error.message.slice(0, 600);
    }
    row.ms = now() - begin;
    row.ended = Date.now();
    cell.used.forced.push(row);
    console.log(`FORCED ${JSON.stringify(row)}`);
  }
}
