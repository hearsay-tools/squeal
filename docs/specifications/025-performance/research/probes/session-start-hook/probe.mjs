#!/usr/bin/env node
// Session-start hook time, repeated, per shape and version, on this machine
// (row 025-64). Meant for a boat.dev sandbox (boat-probe.sh); never a shared
// host: it starts real daemons and full test runs.
//
// Usage: node probe.mjs --bench <bench dir> --plugin <dir> [--plugin <dir>]... --out <dir>
//          [--shapes size-l,wt-3] [--repeat 2] [--cycles 8] [--pre 25000] [--gap 2000]
//
// One run per shape, version and repeat, versions alternating (A B, then B A), each
// on a fresh HOME and store, set up as the bench cell of that shape: copy bench's
// project (2000 files, or 500 in three worktrees), `squeal start`, cold
// `run --all --wait`, the other worktrees started and settled. A keeper session per
// worktree (idle-daemon-ram/keeper.mjs) keeps each daemon alive. Then --cycles cycles:
//
//   edit   one leaf module per worktree, `status --wait` for its test file: a tier runs,
//          so each daemon's idle GC (60 s after its last tier) is due once more
//   C      --pre after the verdicts: compile cache cleared, session start in wt0 (cold,
//          daemon idle, before its idle GC)
//   A      --gap after every daemon logged its idle GC (and, from Wave 16, its idle
//          release): compile cache cleared, session start in wt0, then wt1 and wt2 3 s
//          apart as the bench's sessions start. This is the bench's SessionStart: a
//          HOME whose compile cache has never seen session-start.mjs, 1 to 4 s after
//          the idle GC (bench/results/2026-12-11-0.1.786-vs-0.1.788-*, daemon logs)
//   W      two warm session starts in wt0, 1 s apart
//   K      compile cache cleared, one more cold session start (about 10 s after the GC)
//   E      the hook bundle in a directory without Squeal (Node start, bundle load, exit)
//   N      bare `node -e 0` through hooks/run
//   P      a warm session start under --cpu-prof (profile kept, time not compared)
//
// Every session start is followed by its session end, so one keeper per worktree stays
// the only session. Each sample is one line of samples.jsonl.
import { execFileSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync, appendFileSync } from "node:fs";
import { cpus, totalmem } from "node:os";
import { delimiter, dirname, join } from "node:path";
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";

const { values: o } = parseArgs({
  options: {
    bench: { type: "string" },
    plugin: { type: "string", multiple: true },
    out: { type: "string" },
    shapes: { type: "string", default: "size-l,wt-3" },
    repeat: { type: "string", default: "2" },
    cycles: { type: "string", default: "8" },
    pre: { type: "string", default: "25000" },
    gap: { type: "string", default: "2000" },
    "gc-wait": { type: "string", default: "180000" },
  },
});
const HERE = import.meta.dirname;
const BENCH = o.bench;
const lib = await import(pathToFileURL(join(BENCH, "lib.mjs")).href);
const machine = await import(pathToFileURL(join(BENCH, "machine.mjs")).href);
const { timed, sleep, background, daemonPids, storeProcessPids, squealCommand, waitForBaselines } = lib;
const NODE = process.execPath;
const out = o.out;
mkdirSync(out, { recursive: true });
const log = (m) => console.log(`[${new Date().toISOString()}] ${m}`);
const shapes = o.shapes.split(",");
const CYCLES = Number(o.cycles);
const PRE = Number(o.pre);
const GAP = Number(o.gap);
const GC_WAIT = Number(o["gc-wait"]);

const plugins = o.plugin.map((dir, i) => {
  const version = JSON.parse(readFileSync(join(dir, "package.json"), "utf8")).version;
  return { dir, version, label: version, index: i };
});
for (const [i, p] of plugins.entries())
  if (plugins.some((q, j) => j !== i && q.version === p.version)) p.label = `${p.version}-${i + 1}`;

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
  sha256MiBPerS: [machine.calibrate(), machine.calibrate(), machine.calibrate()],
  plugins: plugins.map(({ version, label }) => ({ version, label })),
  shapes,
  repeat: Number(o.repeat),
  cycles: CYCLES,
  preMs: PRE,
  gapMs: GAP,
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
    for (const args of [["init", "-q", "-b", "main"], ["add", "-A"], ["commit", "-qm", "probe project"]]) {
      const r = await timed("git", args, { cwd: dir, env: gitEnv, timeoutMs: 600_000 });
      if (r.code !== 0) throw new Error(`git ${args[0]}: ${r.stderr}`);
    }
  }
  templates.set(key, dir);
  return dir;
}

/** Every `<ISO> [pid] text` line of the logs in `logDir`. */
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
const IDLE_GC = /^(squeal daemon: )?no tier for \d+ s: /;

/** A leaf module of bench's project (local index 24 of a group of 25 has no child), one per cycle and worktree, within 500 files. */
const leafOf = (cycle, w) => 25 * ((cycle * 3 + w) % 20) + 24;

const keepers = [];

async function runOne(shape, plugin, name) {
  const dir = join(out, "runs", name);
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dir, { recursive: true });
  const work = join(dir, "work");
  const home = join(work, "home");
  const runtime = join(work, "run");
  const empty = join(work, "empty");
  for (const d of [home, runtime, empty]) mkdirSync(d, { recursive: true });
  const cacheDir = join(home, ".cache/squeal/compile-cache");
  const profDir = join(dir, "prof");
  mkdirSync(profDir, { recursive: true });
  const PATH = [dirname(NODE), process.env.PATH].filter(Boolean).join(delimiter);
  const env = { ...process.env, PATH, HOME: home, XDG_RUNTIME_DIR: runtime };
  delete env.CLAUDE_PROJECT_DIR;
  delete env.NODE_COMPILE_CACHE;
  delete env.XDG_CACHE_HOME;
  const [cliCmd, ...cli] = squealCommand(plugin.dir, NODE);
  const squeal = (root, args, timeoutMs) => timed(cliCmd, [...cli, ...args], { env, cwd: root, timeoutMs });
  const run = { name, shape, plugin: plugin.label, version: plugin.version, phases: {} };
  const save = () => writeFileSync(join(dir, "run.json"), `${JSON.stringify(run, null, 2)}\n`);
  const samplesFile = join(dir, "samples.jsonl");
  log(`${name}: setup`);

  const main = join(work, "wt0");
  const files = shape === "size-l" ? 2000 : 500;
  const worktrees = shape === "wt-3" ? 3 : 1;
  await timed("cp", ["-a", await benchTemplate(files), main], { timeoutMs: 600_000 });
  const roots = [main];
  for (let w = 1; w < worktrees; w++) {
    const root = join(work, `wt${w}`);
    await timed("git", ["worktree", "add", "-q", "-b", `wt${w}`, root], { cwd: main, env });
    await timed("cp", ["-a", join(main, "node_modules"), join(root, "node_modules")]);
    roots.push(root);
  }
  const logDir = join(main, ".git/squeal/logs");
  const keep = (root, w) =>
    keepers.push(
      background(
        NODE,
        [join(HERE, "keeper.mjs"), "--root", root, "--plugin", plugin.dir, "--out", join(dir, `keeper-wt${w}.json`)],
        { env, cwd: root },
      ),
    );
  const readStatus = async (root) => {
    const st = await squeal(root, ["status", "--json"], 60_000);
    try {
      return JSON.parse(st.stdout);
    } catch {
      return null;
    }
  };

  const s0 = await squeal(main, ["start"], 120_000);
  run.phases.start = { ms: s0.ms, code: s0.code };
  keep(main, 0);
  const full = await squeal(main, ["run", "--all", "--wait"], 3_600_000);
  run.phases.runAll = { ms: full.ms, code: full.code };
  if (roots.length > 1) {
    run.phases.startOthers = [];
    for (const [w, root] of roots.entries()) {
      if (w === 0) continue;
      const r = await squeal(root, ["start"], 120_000);
      run.phases.startOthers.push({ ms: r.ms, code: r.code });
      keep(root, w);
    }
    run.phases.settleOthers = await waitForBaselines(roots.slice(1), readStatus, { timeoutMs: 300_000 });
  }
  await sleep(3000);
  const daemons = daemonPids();
  run.daemons = [...daemons].map(([root, pid]) => ({ root, pid }));
  save();

  // One hook call as bench/session.mjs makes it: JSON on stdin, through hooks/run.
  const hook = (hookName, root, payload, extraEnv = {}) =>
    timed(
      join(plugin.dir, "hooks/run"),
      [NODE, "--disable-warning=ExperimentalWarning", join(plugin.dir, "dist", `${hookName}.mjs`)],
      {
        input: JSON.stringify({
          transcript_path: `/tmp/${payload.session_id}.jsonl`,
          cwd: root,
          permission_mode: "default",
          ...payload,
        }),
        env: { ...env, CLAUDE_PLUGIN_ROOT: plugin.dir, CLAUDE_PROJECT_DIR: root, ...extraEnv },
        cwd: root,
        timeoutMs: 30_000,
      },
    );
  let gcAt = null;
  const record = (row) => appendFileSync(samplesFile, `${JSON.stringify({ t: Date.now(), run: name, shape, version: plugin.label, sinceGcMs: gcAt === null ? null : Date.now() - gcAt, ...row })}\n`);
  const clearCache = () => rmSync(cacheDir, { recursive: true, force: true });
  /** A session start in worktree `w`, then its session end; `kind` names the sample. */
  const sessionStart = async (cycle, kind, w, extraEnv = {}) => {
    const sessionId = randomUUID();
    const cold = !existsSync(cacheDir) || readdirSync(cacheDir).length === 0;
    const r = await hook(
      "session-start",
      roots[w],
      { session_id: sessionId, hook_event_name: "SessionStart", source: "startup", model: "claude-sonnet-5-5" },
      extraEnv,
    );
    let text = null;
    try {
      text = JSON.parse(r.stdout).hookSpecificOutput?.additionalContext ?? null;
    } catch {}
    record({ cycle, kind, wt: w, cold, ms: r.ms, code: r.code, head: text?.split("\n").slice(0, 2).join(" | ") ?? null, err: r.stderr.slice(0, 300) || undefined });
    const end = await hook("session-end", roots[w], { session_id: sessionId, hook_event_name: "SessionEnd", reason: "other" });
    if (end.code !== 0) record({ cycle, kind: "end-failed", wt: w, ms: end.ms, code: end.code, err: end.stderr.slice(0, 300) });
  };

  for (let c = 0; c < CYCLES; c++) {
    // edit: a tier in every daemon, so each idle GC is due again 60 s after it.
    const editAt = Date.now();
    const waits = roots.map(async (root, w) => {
      const rel = `src/m${leafOf(c, w)}.ts`;
      const path = join(root, rel);
      writeFileSync(path, readFileSync(path, "utf8").replace(/export const V(\d+) = \d+;/, `export const V$1 = ${c + 1};`));
      const st = await squeal(root, ["status", "--wait", "60000", rel, "--json"], 120_000);
      return { w, ms: st.ms, code: st.code };
    });
    record({ cycle: c, kind: "edit", waits: await Promise.all(waits) });
    await sleep(PRE);
    clearCache();
    await sessionStart(c, "C", 0);
    // Wait for every daemon's idle GC line after this cycle's edit.
    const t0 = Date.now();
    let gcs = [];
    for (;;) {
      const lines = logLines(logDir);
      gcs = [...daemons.values()].map((pid) => lines.find((l) => l.pid === pid && l.t >= editAt && IDLE_GC.test(l.text)) ?? null);
      if (gcs.every(Boolean) || Date.now() - t0 > GC_WAIT) break;
      await sleep(250);
    }
    if (!gcs.every(Boolean)) record({ cycle: c, kind: "gc-missing", found: gcs.filter(Boolean).length });
    gcAt = Math.max(...gcs.filter(Boolean).map((g) => g.t), Date.now() - GAP);
    const wait = gcAt + GAP - Date.now();
    if (wait > 0) await sleep(wait);
    clearCache();
    // A: as the bench's sessions start, wt0 first, the others 3 s apart.
    const starts = roots.map(async (_, w) => {
      await sleep(w * 3000);
      await sessionStart(c, "A", w);
    });
    await Promise.all(starts);
    await sleep(3000);
    await sessionStart(c, "W", 0);
    await sleep(1000);
    await sessionStart(c, "W", 0);
    await sleep(1000);
    clearCache();
    await sessionStart(c, "K", 0);
    const e = await hook("session-start", empty, { session_id: randomUUID(), hook_event_name: "SessionStart", source: "startup" }, { CLAUDE_PROJECT_DIR: empty });
    record({ cycle: c, kind: "E", wt: null, ms: e.ms, code: e.code, out: e.stdout.slice(0, 100) });
    const n = await timed(join(plugin.dir, "hooks/run"), [NODE, "-e", "0"], { env, cwd: empty });
    record({ cycle: c, kind: "N", wt: null, ms: n.ms, code: n.code });
    await sessionStart(c, "P", 0, { NODE_OPTIONS: `--cpu-prof --cpu-prof-dir=${profDir}` });
    gcAt = null;
    log(`${name}: cycle ${c + 1}/${CYCLES} done`);
  }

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
  save();
  log(`${name}: done`);
}

for (const [i, shape] of shapes.entries()) {
  for (let k = 0; k < Number(o.repeat); k++) {
    const order = (i + k) % 2 === 0 ? plugins : [...plugins].reverse();
    for (const p of order) {
      const name = `${shape}@${p.label}-r${k + 1}`;
      try {
        await runOne(shape, p, name);
      } catch (error) {
        log(`${name}: failed: ${error.stack ?? error}`);
        for (const kp of keepers.splice(0)) kp.kill("SIGTERM");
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
