// Throwaway probe for row 026-63 (see README.md). Starts one Squeal runner host
// (`squeal runner-host <root> --runner <vitest|node-test>`) as the daemon does
// (channel.ts), speaks its line protocol (protocol.ts) and times start,
// environment(), testFiles(), optional closure() calls and close. Samples the
// host's process tree's private memory and PSS from /proc/<pid>/smaps_rollup.
// Prints one JSON line. Never reads or writes a store, never talks to a daemon.
//
// usage: node listing.mjs --cli <squeal.mjs> --version <v> --root <dir>
//          --runner vitest|node-test [--project <json>] [--inputs <json>]
//          [--exclude <json>] [--closure <n>] [--deadline <ms>] [--label <s>]
import { spawn } from "node:child_process";
import { mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { cpus, loadavg, tmpdir } from "node:os";
import { join } from "node:path";
import { parseArgs } from "node:util";

const { values: arg } = parseArgs({
  options: {
    cli: { type: "string" },
    version: { type: "string" },
    root: { type: "string" },
    runner: { type: "string" },
    project: { type: "string" },
    inputs: { type: "string" },
    exclude: { type: "string" },
    closure: { type: "string", default: "0" },
    deadline: { type: "string", default: "120000" },
    label: { type: "string", default: "" },
  },
});

const MARKER = "\u0001squeal-runner-host ";
const t0 = performance.now();
const ms = () => Math.round(performance.now() - t0);
const load0 = loadavg()[0];

// The daemon's environment without the user's VITEST_MAX_WORKERS (channel.ts).
const env = { ...process.env };
delete env.VITEST_MAX_WORKERS;
const cwd = mkdtempSync(join(tmpdir(), "listing-probe-"));
const child = spawn(
  process.execPath,
  ["--disable-warning=ExperimentalWarning", arg.cli, "runner-host", arg.root, "--runner", arg.runner],
  { cwd, env, stdio: ["pipe", "pipe", "pipe"] },
);
let stderr = "";
child.stderr.setEncoding("utf8").on("data", (c) => (stderr = (stderr + c).slice(-4000)));
const exited = new Promise((resolve) => child.on("exit", (code, signal) => resolve({ code, signal, at: ms() })));

// ---- memory sampler over the host's process tree ----
function children() {
  const byParent = new Map();
  for (const name of readdirSync("/proc")) {
    if (!/^\d+$/.test(name)) continue;
    try {
      const stat = readFileSync(`/proc/${name}/stat`, "utf8");
      const ppid = Number(stat.slice(stat.lastIndexOf(")") + 2).split(" ")[1]);
      if (!byParent.has(ppid)) byParent.set(ppid, []);
      byParent.get(ppid).push(Number(name));
    } catch {}
  }
  return byParent;
}
// Children via /proc/<pid>/task/<tid>/children; a full /proc scan only when that file is missing.
function kids(pid) {
  try {
    const out = [];
    for (const tid of readdirSync(`/proc/${pid}/task`)) {
      const text = readFileSync(`/proc/${pid}/task/${tid}/children`, "utf8").trim();
      if (text !== "") out.push(...text.split(" ").map(Number));
    }
    return out;
  } catch {
    return children().get(pid) ?? [];
  }
}
function tree(pid) {
  const out = [];
  const stack = [pid];
  while (stack.length > 0) {
    const p = stack.pop();
    out.push(p);
    for (const c of kids(p)) stack.push(c);
  }
  return out;
}
function rollup(pid) {
  try {
    const text = readFileSync(`/proc/${pid}/smaps_rollup`, "utf8");
    const kb = (key) => Number(new RegExp(`^${key}:\\s+(\\d+)`, "m").exec(text)?.[1] ?? 0);
    return { priv: kb("Private_Clean") + kb("Private_Dirty"), pss: kb("Pss"), rss: kb("Rss") };
  } catch {
    return { priv: 0, pss: 0, rss: 0 };
  }
}
let phase = "start";
const peak = {};
let maxProcs = 0;
function sample() {
  if (child.pid === undefined || child.exitCode !== null) return;
  const pids = tree(child.pid);
  maxProcs = Math.max(maxProcs, pids.length);
  let priv = 0;
  let pss = 0;
  for (const p of pids) {
    const r = rollup(p);
    priv += r.priv;
    pss += r.pss;
  }
  const cur = (peak[phase] ??= { privMb: 0, pssMb: 0 });
  cur.privMb = Math.max(cur.privMb, Math.round(priv / 1024));
  cur.pssMb = Math.max(cur.pssMb, Math.round(pss / 1024));
}
const sampler = setInterval(sample, 50);

// ---- protocol ----
let nextId = 1;
const waiting = new Map();
let buffered = "";
const notes = [];
child.stdout.setEncoding("utf8").on("data", (chunk) => {
  buffered += chunk;
  let nl = buffered.indexOf("\n");
  while (nl >= 0) {
    const line = buffered.slice(0, nl);
    buffered = buffered.slice(nl + 1);
    nl = buffered.indexOf("\n");
    const at = line.indexOf(MARKER);
    if (at < 0) continue;
    const msg = JSON.parse(line.slice(at + MARKER.length));
    if ("id" in msg) {
      const w = waiting.get(msg.id);
      waiting.delete(msg.id);
      if (w !== undefined) ("e" in msg ? w.reject(new Error(msg.e.message)) : w.resolve(msg.r));
    } else if (msg.ev === "note") notes.push(msg.text.slice(0, 300));
  }
});
function call(m, a = []) {
  const id = nextId++;
  return new Promise((resolve, reject) => {
    waiting.set(id, { resolve, reject });
    child.stdin.write(`${MARKER}${JSON.stringify({ id, m, a })}\n`);
  });
}

const deadline = Number(arg.deadline);
const timer = setTimeout(() => {
  for (const w of waiting.values()) w.reject(new Error(`deadline ${deadline} ms`));
}, deadline);

const isVitest = arg.runner === "vitest";
const policy = {
  observe: false,
  exclude: isVitest && arg.exclude !== undefined ? JSON.parse(arg.exclude) : [],
  excludeProjects: [],
  coverage: false,
  coverageChildren: false,
  ...(isVitest ? {} : { tierSize: 4, ...(arg.inputs === undefined ? {} : { inputs: JSON.parse(arg.inputs) }) }),
};
const options = isVitest
  ? { childEnv: {} }
  : { childEnv: {}, process: { project: JSON.parse(arg.project), tempDir: cwd } };

const out = { label: arg.label, runner: arg.runner, root: arg.root, load1: load0, cpus: cpus().length };
try {
  await call("start", [{ protocol: 1, version: arg.version, runner: arg.runner, options, policy }]);
  out.startMs = ms();
  phase = "environment";
  const envs = await call("environment");
  out.environmentMs = ms();
  out.projects = envs.length;
  if (process.env.ENV_DUMP !== undefined) {
    (await import("node:fs")).writeFileSync(process.env.ENV_DUMP, JSON.stringify(envs));
  }
  phase = "testFiles";
  const files = await call("testFiles");
  out.testFilesMs = ms();
  out.files = files.length;
  if (process.env.LISTING_DUMP !== undefined) {
    (await import("node:fs")).writeFileSync(process.env.LISTING_DUMP, JSON.stringify(files));
  }
  const n = Number(arg.closure);
  if (n > 0) {
    phase = "closure";
    // CLOSURE_REFS: a JSON file of the refs to ask for instead of the first N listed.
    const pick =
      process.env.CLOSURE_REFS === undefined
        ? files.slice(0, n)
        : JSON.parse((await import("node:fs")).readFileSync(process.env.CLOSURE_REFS, "utf8"));
    const closures = await Promise.all(pick.map((f) => call("closure", [f])));
    out.closureMs = ms();
    out.closureFiles = pick.length;
    out.closurePaths = closures.reduce((s, c) => s + (c?.paths?.length ?? 0), 0);
    if (process.env.CLOSURE_DUMP !== undefined) {
      (await import("node:fs")).writeFileSync(process.env.CLOSURE_DUMP, JSON.stringify(closures));
    }
  }
} catch (error) {
  out.error = error instanceof Error ? error.message : String(error);
} finally {
  clearTimeout(timer);
  phase = "close";
  const closing = call("close").catch(() => null);
  const bound = new Promise((r) => setTimeout(() => r("bound"), 10_000).unref());
  out.closeReply = (await Promise.race([closing.then(() => "ok"), bound])) === "ok" ? ms() : null;
  child.stdin.end();
  const ended = await Promise.race([exited, new Promise((r) => setTimeout(() => r(null), 10_000).unref())]);
  if (ended === null) {
    // Kill the whole tree the host left.
    for (const p of tree(child.pid).reverse()) {
      try {
        process.kill(p, "SIGKILL");
      } catch {}
    }
    out.killed = true;
    out.exit = await exited;
  } else out.exit = ended;
  out.closedMs = out.exit.at;
  clearInterval(sampler);
  out.peak = peak;
  out.maxProcs = maxProcs;
  out.load1End = loadavg()[0];
  if (notes.length > 0) out.notes = notes.slice(0, 5);
  if (out.error !== undefined) out.stderr = stderr.slice(-1500);
  rmSync(cwd, { recursive: true, force: true });
  process.stdout.write(`${JSON.stringify(out)}\n`, () => process.exit(0));
}
