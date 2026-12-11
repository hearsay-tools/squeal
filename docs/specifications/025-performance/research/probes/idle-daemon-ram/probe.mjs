#!/usr/bin/env node
// Settled idle memory of Squeal daemons, per scenario and version, on this
// machine. Meant for a boat.dev sandbox (boat-probe.sh); never a shared host:
// it starts real daemons and full test runs.
//
// Usage: node probe.mjs --bench <bench dir> --plugin <plugin dir> [--plugin <dir>]...
//          --out <dir> [--source <squeal source .tar.zst>]... [--scenarios size-l,wt-3,squeal]
//          [--repeat 1] [--steps 24] [--after-gc 120000] [--later 300000] [--gc-wait 900000]
//
// --source i is Squeal's own repository at the ref of --plugin i (scenario squeal).
// Scenarios, each on a fresh HOME and store, one at a time:
//   size-l  bench's 2000-file project: start, cold `run --all --wait`, one scripted
//           session of --steps steps (bench/session.mjs, seed 100, as the size-l cell)
//   wt-3    bench's 500-file project in three worktrees: start and full run in the
//           first, start in the others, wait for their baselines, then three sessions
//           at once, 3 s apart (as the wt-3 cell)
//   squeal  a clone of Squeal's repository at that ref, dependencies installed:
//           start, wait until its baseline settles (tests listed, files counted), no edits
// After the work: wait for each daemon's idle GC log line (`no tier for 60 s: ...`)
// after the work ended, then --after-gc, read every daemon, its descendants and the
// store processes in full (reading 1); --later after that, read again (reading 2).
// PSS and RSS of the same processes every 5 s from the work's end to reading 2.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { cpus, totalmem } from "node:os";
import { delimiter, dirname, join } from "node:path";
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";
import { quick, reading } from "./mem.mjs";

const { values: o } = parseArgs({
  options: {
    bench: { type: "string" },
    plugin: { type: "string", multiple: true },
    source: { type: "string", multiple: true, default: [] },
    out: { type: "string" },
    scenarios: { type: "string", default: "size-l,wt-3,squeal" },
    repeat: { type: "string", default: "1" },
    steps: { type: "string", default: "24" },
    "after-gc": { type: "string", default: "120000" },
    later: { type: "string", default: "300000" },
    "gc-wait": { type: "string", default: "900000" },
  },
});
const HERE = import.meta.dirname;
const BENCH = o.bench;
const lib = await import(pathToFileURL(join(BENCH, "lib.mjs")).href);
const machine = await import(pathToFileURL(join(BENCH, "machine.mjs")).href);
const { timed, sleep, background, daemonPids, storeProcessPids, procStat, allPids, cmdline, squealCommand, waitForBaselines } = lib;
const NODE = process.execPath;
const out = o.out;
mkdirSync(out, { recursive: true });
const log = (m) => console.log(`[${new Date().toISOString()}] ${m}`);
const scenarios = o.scenarios.split(",");
const AFTER_GC = Number(o["after-gc"]);
const LATER = Number(o.later);
const GC_WAIT = Number(o["gc-wait"]);

const plugins = o.plugin.map((dir, i) => {
  const version = JSON.parse(readFileSync(join(dir, "package.json"), "utf8")).version;
  return { dir, version, label: version, source: o.source[i] ?? null, index: i };
});
for (const [i, p] of plugins.entries())
  if (plugins.some((q, j) => j !== i && q.version === p.version)) p.label = `${p.version}-${i + 1}`;
if (scenarios.includes("squeal") && plugins.some((p) => !p.source))
  throw new Error("scenario squeal needs one --source per --plugin");

const cpuinfo = readFileSync("/proc/cpuinfo", "utf8");
const meta = {
  startedAt: new Date().toISOString(),
  node: process.version,
  cpuModel: cpus()[0]?.model,
  bogomips: Number(/bogomips\s*:\s*([\d.]+)/.exec(cpuinfo)?.[1]),
  family: /cpu family\s*:\s*(\d+)/.exec(cpuinfo)?.[1],
  model: /^model\s*:\s*(\d+)/m.exec(cpuinfo)?.[1],
  vcpus: cpus().length,
  memGiB: +(totalmem() / 2 ** 30).toFixed(1),
  kernel: readFileSync("/proc/sys/kernel/osrelease", "utf8").trim(),
  glibc: (() => {
    try {
      return execFileSync("ldd", ["--version"], { encoding: "utf8" }).split("\n")[0];
    } catch {
      return null;
    }
  })(),
  sha256MiBPerS: [machine.calibrate(), machine.calibrate(), machine.calibrate()],
  plugins: plugins.map(({ version, label }) => ({ version, label })),
  scenarios,
  repeat: Number(o.repeat),
  steps: Number(o.steps),
  afterGcMs: AFTER_GC,
  laterMs: LATER,
};
writeFileSync(join(out, "meta.json"), `${JSON.stringify(meta, null, 2)}\n`);
log(`machine ${meta.cpuModel} bogomips ${meta.bogomips} x${meta.vcpus}, node ${meta.node}`);

const gitEnv = {
  ...process.env,
  GIT_AUTHOR_NAME: "probe",
  GIT_AUTHOR_EMAIL: "probe@example.invalid",
  GIT_COMMITTER_NAME: "probe",
  GIT_COMMITTER_EMAIL: "probe@example.invalid",
};
const commitAll = async (dir) => {
  for (const args of [["init", "-q", "-b", "main"], ["add", "-A"], ["commit", "-qm", "probe project"]]) {
    const r = await timed("git", args, { cwd: dir, env: gitEnv, timeoutMs: 600_000 });
    if (r.code !== 0) throw new Error(`git ${args[0]} in ${dir}: ${r.stderr}`);
  }
};

// Templates: bench's generated projects (as run-all.mjs builds them), and one Squeal clone per plugin.
const templates = new Map();
async function benchTemplate(files) {
  const key = `p${files}`;
  if (templates.has(key)) return templates.get(key);
  const dir = join(`${out}-templates`, key);
  if (!existsSync(join(dir, "node_modules"))) {
    log(`template ${key}`);
    await timed(NODE, [join(BENCH, "gen-project.mjs"), dir, String(files)]);
    const inst = await timed("pnpm", ["install", "--silent"], { cwd: dir, timeoutMs: 600_000 });
    if (inst.code !== 0) throw new Error(`pnpm install failed: ${inst.stderr}`);
    await commitAll(dir);
  }
  templates.set(key, dir);
  return dir;
}
async function squealTemplate(plugin) {
  // Keyed by the source's content: a later run in the same sandbox may give another ref at the same position.
  const key = `squeal-${createHash("sha256").update(readFileSync(plugin.source)).digest("hex").slice(0, 12)}`;
  if (templates.has(key)) return templates.get(key);
  const dir = join(`${out}-templates`, key);
  if (!existsSync(join(dir, "node_modules"))) {
    log(`template ${key} from ${plugin.source}`);
    rmSync(dir, { recursive: true, force: true });
    mkdirSync(dir, { recursive: true });
    const x = await timed("tar", ["--zstd", "-xf", plugin.source, "-C", dir], { timeoutMs: 600_000 });
    if (x.code !== 0) throw new Error(`tar: ${x.stderr}`);
    await commitAll(dir);
    // Squeal's own pnpm version (packageManager) through corepack; the lockfile as committed.
    const inst = await timed("corepack", ["pnpm", "install", "--frozen-lockfile"], {
      cwd: dir,
      env: { ...process.env, COREPACK_ENABLE_DOWNLOAD_PROMPT: "0", CI: "true" },
      timeoutMs: 1_200_000,
    });
    meta.squealInstall ??= {};
    meta.squealInstall[key] = { code: inst.code, tail: (inst.stdout + inst.stderr).slice(-600) };
    if (inst.code !== 0) throw new Error(`squeal install failed: ${inst.stderr.slice(-2000)}`);
  }
  templates.set(key, dir);
  return dir;
}

/** Live descendants of `root` (not `root`), by ppid. */
function descendants(root) {
  const kids = new Map();
  for (const pid of allPids()) {
    const s = procStat(pid);
    if (!s) continue;
    if (!kids.has(s.ppid)) kids.set(s.ppid, []);
    kids.get(s.ppid).push(pid);
  }
  const outPids = [];
  const stack = [...(kids.get(root) ?? [])];
  while (stack.length) {
    const p = stack.pop();
    outPids.push(p);
    stack.push(...(kids.get(p) ?? []));
  }
  return outPids;
}

const exe = (pid) => {
  try {
    return execFileSync("readlink", [`/proc/${pid}/exe`], { encoding: "utf8" }).trim();
  } catch {
    return null;
  }
};

/** Every `[pid] ...` line of the daemon and store-process logs in `logDir`, parsed. */
function logLines(logDir) {
  const lines = [];
  if (!existsSync(logDir)) return lines;
  for (const f of readdirSync(logDir)) {
    for (const line of readFileSync(join(logDir, f), "utf8").split("\n")) {
      const m = /^(\S+Z) \[(\d+)\] (.*)$/.exec(line);
      if (m) lines.push({ file: f, t: Date.parse(m[1]), pid: Number(m[2]), text: m[3] });
    }
  }
  return lines;
}

/** Each worktree's session end in the running scenario, by root. */
const ownEnd = new Map();

/** Every keeper started, so a failed run's catch can end them. */
const allKeepers = [];

const IDLE_GC = /^(squeal daemon: )?no tier for \d+ s: /;

/** A full reading of every daemon (and its descendants) and every store process. */
function readAll(daemons) {
  const r = { at: Date.now(), daemons: [], stores: [] };
  for (const [root, pid] of daemons) {
    r.daemons.push({
      root,
      ...reading(pid),
      cmd: cmdline(pid).slice(0, 300),
      children: descendants(pid).map((c) => ({ ...reading(c), cmd: cmdline(c).slice(0, 300) })),
    });
  }
  for (const [pid, name] of storeProcessPids()) r.stores.push({ name, ...reading(pid), cmd: cmdline(pid).slice(0, 300) });
  return r;
}

async function runScenario(sc, plugin, name) {
  const dir = join(out, "runs", name);
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dir, { recursive: true });
  const work = join(dir, "work");
  const home = join(work, "home");
  const runtime = join(work, "run");
  for (const d of [home, runtime]) mkdirSync(d, { recursive: true });
  const PATH = [dirname(NODE), process.env.PATH].filter(Boolean).join(delimiter);
  const env = { ...process.env, PATH, HOME: home, XDG_RUNTIME_DIR: runtime };
  delete env.CLAUDE_PROJECT_DIR;
  const [cliCmd, ...cli] = squealCommand(plugin.dir, NODE);
  const squeal = (root, args, timeoutMs) => timed(cliCmd, [...cli, ...args], { env, cwd: root, timeoutMs });
  const run = { name, scenario: sc, plugin: plugin.label, version: plugin.version, phases: {} };
  const save = () => writeFileSync(join(dir, "run.json"), `${JSON.stringify(run, null, 2)}\n`);
  log(`${name}: setup`);

  const main = join(work, "wt0");
  const files = sc === "size-l" ? 2000 : 500;
  const template = sc === "squeal" ? await squealTemplate(plugin) : await benchTemplate(files);
  await timed("cp", ["-a", template, main], { timeoutMs: 600_000 });
  const roots = [main];
  if (sc === "wt-3") {
    for (let w = 1; w < 3; w++) {
      const root = join(work, `wt${w}`);
      await timed("git", ["worktree", "add", "-q", "-b", `wt${w}`, root], { cwd: main, env });
      await timed("cp", ["-a", join(main, "node_modules"), join(root, "node_modules")]);
      roots.push(root);
    }
  }
  // One open, idle agent session per worktree for the whole run (keeper.mjs): a daemon
  // stops 3 s after its last session ends, so the scripted session alone would end it.
  const keepers = allKeepers;
  const keep = (root, w) =>
    keepers.push(
      background(NODE, [join(HERE, "keeper.mjs"), "--root", root, "--plugin", plugin.dir, "--out", join(dir, `keeper-wt${w}.json`)], { env, cwd: root }),
    );
  const t0 = Date.now();
  const s0 = await squeal(main, ["start"], 120_000);
  run.phases.start = { ms: s0.ms, code: s0.code };
  keep(main, 0);
  const readStatus = async (root) => {
    const st = await squeal(root, ["status", "--json"], 60_000);
    try {
      return JSON.parse(st.stdout);
    } catch {
      return null;
    }
  };
  if (sc === "squeal") {
    log(`${name}: wait for the baseline`);
    [run.phases.settle] = await waitForBaselines([main], readStatus, { timeoutMs: 900_000 });
  } else {
    log(`${name}: run --all`);
    const full = await squeal(main, ["run", "--all", "--wait"], 3_600_000);
    run.phases.runAll = { ms: full.ms, code: full.code };
    if (roots.length > 1) {
      run.phases.startOthers = [];
      for (const root of roots.slice(1)) {
        const r = await squeal(root, ["start"], 120_000);
        run.phases.startOthers.push({ ms: r.ms, code: r.code });
        keep(root, roots.indexOf(root));
      }
      run.phases.settleOthers = await waitForBaselines(roots.slice(1), readStatus, { timeoutMs: 300_000 });
    }
    log(`${name}: sessions`);
    ownEnd.clear();
    const sessions = roots.map(async (root, w) => {
      await sleep(w * 3000);
      const file = join(dir, `session-wt${w}.jsonl`);
      const r = await timed(
        NODE,
        [
          join(BENCH, "session.mjs"),
          "--root", root,
          "--plugin", plugin.dir,
          "--files", String(files),
          "--seed", String(100 + w),
          "--steps", o.steps,
          "--out", file,
        ],
        { env, cwd: root, timeoutMs: 3_600_000 },
      );
      if (r.code !== 0) writeFileSync(join(dir, `session-wt${w}.err`), r.stdout + r.stderr);
      ownEnd.set(root, Date.now());
      return { worktree: w, ms: r.ms, code: r.code, endedAt: new Date().toISOString() };
    });
    run.phases.sessions = await Promise.all(sessions);
  }
  const workEnd = Date.now();
  // Each worktree's own work ends with its own session: a daemon whose session ended first goes
  // idle, and runs its idle GC, while the others still work (wt-3, 2026-12-11).
  const endOf = (root) => ownEnd.get(root) ?? workEnd;
  run.phases.work = { ms: workEnd - t0, endedAt: new Date(workEnd).toISOString() };
  const daemons = daemonPids();
  run.daemons = [...daemons].map(([root, pid]) => ({ root, pid, exe: exe(pid) }));
  save();

  // Idle: a PSS/RSS series every 5 s; wait for each daemon's idle GC after the work.
  const logDir = join(main, ".git/squeal/logs");
  const series = [];
  const sample = () => {
    const row = { t: Date.now(), daemons: {}, stores: {} };
    for (const [root, pid] of daemons) row.daemons[root] = quick(pid);
    for (const [pid] of storeProcessPids()) row.stores[pid] = quick(pid);
    series.push(row);
  };
  sample();
  const sampler = setInterval(sample, 5000);
  log(`${name}: idle, waiting for the idle GC of ${daemons.size} daemon(s)`);
  // A daemon whose last tier ended over 60 s before its session did ran its idle GC before that
  // end (the session's last status reads and Stop hook are no tier). Its latest GC line counts once
  // its session ended 90 s ago and it used under 2% of a core over the last 30 s: no tier runs.
  const cpu = new Map([...daemons.values()].map((pid) => [pid, []]));
  const quiet = (pid) => {
    const h = cpu.get(pid);
    const now = h.at(-1);
    const then = h.findLast((x) => x.t <= now.t - 30_000);
    return then !== undefined && now.cpuS - then.cpuS < 0.02 * ((now.t - then.t) / 1000);
  };
  const gcOf = () => {
    const lines = logLines(logDir);
    const now = Date.now();
    for (const [pid, h] of cpu) {
      const st = procStat(pid);
      if (st) h.push({ t: now, cpuS: st.ownCpuS });
    }
    return [...daemons].map(([root, pid]) => {
      const own = lines.filter((l) => l.pid === pid);
      const after = own.find((l) => IDLE_GC.test(l.text) && l.t >= endOf(root) - 2000);
      const last = own.filter((l) => IDLE_GC.test(l.text)).at(-1) ?? null;
      if (after) return { root, pid, gc: after, beforeOwnEnd: false };
      if (last && now >= endOf(root) + 90_000 && quiet(pid)) return { root, pid, gc: last, beforeOwnEnd: true };
      return { root, pid, gc: null, lastBefore: last };
    });
  };
  let gcs = gcOf();
  while (gcs.some((g) => !g.gc) && Date.now() - workEnd < GC_WAIT) {
    await sleep(2000);
    gcs = gcOf();
  }
  const gcAt = Math.max(...gcs.map((g) => g.gc?.t ?? Date.now()));
  // Everything each daemon logged from 1 s before its GC to 10 s after it (the candidate's release line, say).
  const lines = logLines(logDir);
  run.idleGc = gcs.map((g) => ({
    ...g,
    around: g.gc ? lines.filter((l) => l.pid === g.pid && l.t >= g.gc.t - 1000 && l.t <= g.gc.t + 10_000).map((l) => l.text) : [],
    secondsAfterWork: g.gc ? (g.gc.t - endOf(g.root)) / 1000 : null,
  }));
  save();
  await sleep(Math.max(0, gcAt + AFTER_GC - Date.now()));
  log(`${name}: reading 1`);
  run.reading1 = readAll(daemons);
  save();
  await sleep(LATER);
  log(`${name}: reading 2`);
  run.reading2 = readAll(daemons);
  clearInterval(sampler);
  // Any later GC or memory lines (V8's own reducer logs nothing; Squeal's lines would show here).
  run.laterLines = logLines(logDir)
    .filter((l) => [...daemons.values()].includes(l.pid) && l.t > gcAt + 10_000)
    .map((l) => `${new Date(l.t).toISOString()} [${l.pid}] ${l.text}`)
    .slice(-50);
  writeFileSync(join(dir, "series.json"), JSON.stringify(series));
  save();

  run.keepersAlive = keepers.map((k) => k.exitCode === null && k.signalCode === null);
  save();
  for (const k of keepers.splice(0)) k.kill("SIGTERM");
  for (const root of roots) await squeal(root, ["stop"], 60_000);
  for (let i = 0; i < 100 && daemonPids().size > 0; i++) await sleep(200);
  if (existsSync(logDir)) cpSync(logDir, join(dir, "logs"), { recursive: true });
  for (const pid of [...daemonPids().values(), ...storeProcessPids().keys()]) {
    try {
      process.kill(pid, "SIGKILL");
    } catch {}
  }
  await sleep(1000);
  rmSync(work, { recursive: true, force: true });
  log(`${name}: done`);
}

for (const [i, sc] of scenarios.entries()) {
  for (let k = 0; k < Number(o.repeat); k++) {
    const order = (i + k) % 2 === 0 ? plugins : [...plugins].reverse();
    for (const p of order) {
      const name = `${sc}@${p.label}${Number(o.repeat) > 1 ? `-r${k + 1}` : ""}`;
      try {
        await runScenario(sc, p, name);
      } catch (error) {
        log(`${name}: failed: ${error.stack ?? error}`);
        for (const k of allKeepers.splice(0)) k.kill("SIGTERM");
        mkdirSync(join(out, "runs", name), { recursive: true });
        writeFileSync(join(out, "runs", name, "error.txt"), String(error.stack ?? error));
        for (const pid of [...daemonPids().values(), ...storeProcessPids().keys()]) {
          try {
            process.kill(pid, "SIGKILL");
          } catch {}
        }
      }
    }
  }
}
meta.endedAt = new Date().toISOString();
writeFileSync(join(out, "meta.json"), `${JSON.stringify(meta, null, 2)}\n`);
const rep = await timed(NODE, [join(HERE, "report.mjs"), out]);
writeFileSync(join(out, "summary.md"), rep.stdout + (rep.code ? `\nreport.mjs failed:\n${rep.stderr}` : ""));
log("all done");
