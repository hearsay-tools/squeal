// Probe 1383: one version, six worktrees, the ambient load of bench/load.mjs, scripted sessions.
// node cell.mjs --label beta.265 --backend rust|ts --plugin <dir> [--squeal-bin <bin>]
//   --template <dir> --files 500 --worktrees 6 --seed 1 --steps 16 --out <dir> --work <dir> [--exits <bpftrace out>]
// Differs from the `stress` cell: the load starts after the first full run, and the cell ends when
// every session has come to its last, broad edit instead of waiting for that edit's whole suite.
import { execFileSync, fork } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { parseArgs } from "node:util";
import { background, baselineSettled, sleep, squealCommand, timed } from "../bench/lib.mjs";
import { allPids, procStat } from "../bench/processes.mjs";

const { values: o } = parseArgs({
  options: Object.fromEntries(
    ["label", "backend", "plugin", "squeal-bin", "template", "files", "worktrees", "seed", "steps", "out", "work", "exits", "load"].map(
      (k) => [k, { type: "string" }],
    ),
  ),
});
const HERE = import.meta.dirname;
const NODE = process.execPath;
const N = Number(o.worktrees);
mkdirSync(o.out, { recursive: true });
const home = join(o.work, "home");
const env = {
  HOME: home,
  PATH: `${dirname(NODE)}:/usr/local/bin:/usr/bin:/bin`,
  XDG_RUNTIME_DIR: join(o.work, "run"),
  XDG_CACHE_HOME: join(o.work, "cache"),
  TMPDIR: join(o.work, "tmp"),
  GIT_NO_REPLACE_OBJECTS: "1",
};
for (const d of [home, env.XDG_RUNTIME_DIR, env.XDG_CACHE_HOME, env.TMPDIR]) mkdirSync(d, { recursive: true, mode: 0o700 });
const T0 = Date.now();
const cell = { label: o.label, seed: Number(o.seed), phases: {}, errors: [] };
const log = (m) => console.log(`[${((Date.now() - T0) / 1000).toFixed(0)}s] ${o.label}: ${m}`);
const rust = o.backend === "rust";
const [cmd, ...pre] = rust ? [o["squeal-bin"]] : squealCommand(o.plugin, NODE);
const squeal = (root, args, timeoutMs = 900_000) => timed(cmd, [...pre, ...args], { env, cwd: root, timeoutMs });
const must = (r, what) => {
  if (r.code !== 0) throw Error(`${what}: ${r.code} ${r.stdout.slice(-500)} ${r.stderr.slice(-500)}`);
  return r;
};

const roots = [join(o.work, "wt0")];
must(await timed("cp", ["-a", o.template, roots[0]], { env }), "copy");
for (let w = 1; w < N; w++) {
  const root = join(o.work, `wt${w}`);
  must(await timed("git", ["worktree", "add", "-q", "-b", `wt${w}`, root], { cwd: roots[0], env }), "worktree");
  must(await timed("cp", ["-a", join(roots[0], "node_modules"), join(root, "node_modules")], { env }), "modules");
  roots.push(root);
}

const cmdline = (pid) => {
  try {
    return readFileSync(`/proc/${pid}/cmdline`, "utf8").split("\0");
  } catch {
    return [];
  }
};
/** Squeal's own long-lived processes, one daemon for the clone or one per worktree plus the store's. */
const daemons = () =>
  allPids().filter((pid) => {
    const a = cmdline(pid);
    return rust ? ["--serve-live-inherited", "--serve-live"].includes(a[1]) : a.some((x, i) => x.endsWith("/squeal.mjs") && ["daemon", "store-process"].includes(a[i + 1]));
  });
const peak = new Map();
/** CPU seconds so far: Squeal's own processes, and everything they started (tests, Git). */
function clock() {
  const stats = new Map();
  for (const pid of allPids()) {
    const s = procStat(pid);
    if (s) stats.set(pid, s);
  }
  const own = new Set(daemons());
  for (const pid of own) {
    const s = stats.get(pid);
    if (!s) continue;
    let below = s.childCpuS;
    for (const c of stats.values()) {
      let p = c;
      let hit = false;
      for (let i = 0; i < 20 && p && !hit; i++) {
        if (own.has(p.pid)) break;
        hit = p.ppid === pid;
        p = stats.get(p.ppid);
      }
      if (hit) below += c.ownCpuS + c.childCpuS;
    }
    const id = `${pid}:${s.startTicks}`;
    const old = peak.get(id) ?? { own: 0, below: 0 };
    peak.set(id, { own: Math.max(old.own, s.ownCpuS), below: Math.max(old.below, below) });
  }
  let daemon = 0;
  let children = 0;
  for (const p of peak.values()) {
    daemon += p.own;
    children += p.below;
  }
  return { daemon, children };
}
const machine = () => {
  const [user, nice, sys, idle, io, irq, soft, steal] = readFileSync("/proc/stat", "utf8").split("\n")[0].trim().split(/\s+/).slice(1).map(Number);
  return { idle: idle + io, steal, total: user + nice + sys + idle + io + irq + soft + steal };
};
/** CPU seconds of ended processes by name, from the bpftrace that runs beside (its last full print). */
const exits = () => {
  if (!o.exits || !existsSync(o.exits)) return null;
  const last = readFileSync(o.exits, "utf8").split("=tick\n").at(-2) ?? "";
  return Object.fromEntries([...last.matchAll(/^@(\w+)\[(.*)\]: (\d+)$/gm)].map((m) => [`${m[1]}:${m[2]}`, Number(m[3])]));
};
async function quiet(maxMs) {
  const t = Date.now();
  let a = machine();
  for (let calm = 0; Date.now() - t < maxMs; ) {
    await sleep(2000);
    const b = machine();
    calm = 1 - (b.idle - a.idle) / (b.total - a.total) < 0.06 ? calm + 1 : 0;
    a = b;
    if (calm >= 2) return { ms: Date.now() - t, calm: true };
  }
  return { ms: Date.now() - t, calm: false };
}
async function settle(root) {
  const t = Date.now();
  let j;
  while (Date.now() - t < 240_000) {
    const r = await squeal(root, ["status", "--json"], 60_000);
    try {
      j = JSON.parse(r.stdout);
      if (rust) j.daemon = undefined;
      if (baselineSettled(j) && j.testFileCounts?.current === Number(o.files)) return { ms: Date.now() - t, settled: true };
    } catch {}
    await sleep(1000);
  }
  cell.errors.push(`not settled: ${JSON.stringify(j?.testFileCounts)}`);
  return { ms: Date.now() - t, settled: false };
}

let load;
const children = [];
try {
  log("start and full run, without the load");
  must(await squeal(roots[0], ["start"]), "start");
  const full = must(await squeal(roots[0], ["run", "--all", "--wait", "600000"]), "run --all");
  cell.phases.runAllMs = full.ms;
  cell.phases.settleMain = await settle(roots[0]);
  cell.phases.startOthers = [];
  for (const root of roots.slice(1)) cell.phases.startOthers.push(must(await squeal(root, ["start"]), "start").ms);
  cell.phases.settleOthers = await Promise.all(roots.slice(1).map(settle));
  cell.phases.quiet = await quiet(60_000);
  log(`ready: full run ${(full.ms / 1000).toFixed(0)} s, ${JSON.stringify(cell.phases.quiet)}`);

  load = background(NODE, [join(HERE, "../bench/load.mjs"), o.load ?? "100"], { env });
  await sleep(5000);
  const c0 = clock();
  const m0 = machine();
  const e0 = exits();
  const at0 = Date.now();
  const sampler = setInterval(clock, 2000);
  for (const [w, root] of roots.entries()) {
    if (w) await sleep(3000);
    const file = join(o.out, `session-wt${w}.jsonl`);
    const args = ["--root", root, "--plugin", o.plugin, "--files", o.files, "--seed", String(Number(o.seed) * 100 + w), "--steps", o.steps, "--out", file, "--backend", o.backend, ...(rust ? ["--squeal-bin", o["squeal-bin"]] : [])];
    const child = fork(join(HERE, "session.mjs"), args, { cwd: root, env, execArgv: [], detached: true });
    child.on("exit", (code) => child.ended ?? cell.errors.push(`wt${w} ended early: ${code}`));
    children.push({ child, file });
  }
  const atBroad = ({ file }) => existsSync(file) && readFileSync(file, "utf8").includes('"broad-start"');
  while (!children.every(atBroad) && Date.now() - at0 < 1_500_000) await sleep(1000);
  if (!children.every(atBroad)) cell.errors.push("sessions over their limit");
  clearInterval(sampler);
  const c1 = clock();
  const m1 = machine();
  cell.sessionS = (Date.now() - at0) / 1000;
  await sleep(3000);
  const e1 = exits();
  cell.cpu = { daemonS: c1.daemon - c0.daemon, childrenS: c1.children - c0.children };
  cell.exits = e0 && e1 && Object.fromEntries(Object.entries(e1).map(([k, v]) => [k, v - (e0[k] ?? 0)]).filter(([, v]) => v > 0));
  cell.steal = (m1.steal - m0.steal) / (m1.total - m0.total);
  cell.idle = (m1.idle - m0.idle) / (m1.total - m0.total);
  log(`sessions ${cell.sessionS.toFixed(0)} s, ${JSON.stringify(cell.cpu)}, steal ${(100 * cell.steal).toFixed(1)} %`);
} catch (e) {
  cell.errors.push(String(e.stack));
}
for (const { child } of children) {
  child.ended = true;
  try {
    process.kill(-child.pid, "SIGKILL");
  } catch {}
}
load?.kill("SIGTERM");
for (const root of roots) await squeal(root, ["stop"], 60_000);
await sleep(3000);
for (const pid of daemons()) {
  try {
    process.kill(pid, "SIGKILL");
  } catch {}
}
const store = join(roots[0], ".git/squeal");
for (const f of ["store.sqlite", "store.sqlite-wal", "logs"]) if (existsSync(join(store, f))) cpSync(join(store, f), join(o.out, f), { recursive: true });
cell.left = execFileSync("bash", ["-c", "pgrep -fa 'vitest|squeal' | grep -v cell.mjs | wc -l"], { encoding: "utf8" }).trim();
writeFileSync(join(o.out, "cell.json"), JSON.stringify(cell, null, 2));
log(`done, errors: ${JSON.stringify(cell.errors)}`);
process.exit(0);
