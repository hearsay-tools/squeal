// Temporary (032-1018): the session-start hook, stable beside the Rust binaries, on one machine.
// node start.mjs --files N --out DIR --stable PLUGIN --rust NAME=BIN=PLUGIN [--rust ...] [--rounds 5]
import { randomUUID } from "node:crypto";
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { parseArgs } from "node:util";
import { cpuJiffies, sleep, timed, waitForQuiet } from "../lib.mjs";

const { values: o } = parseArgs({
  options: {
    files: { type: "string" },
    out: { type: "string" },
    stable: { type: "string" },
    rust: { type: "string", multiple: true, default: [] },
    rounds: { type: "string", default: "5" },
    calls: { type: "string", default: "8" },
  },
});
const files = Number(o.files);
const out = resolve(o.out);
mkdirSync(out, { recursive: true });
const NODE = process.execPath;
const legs = [
  { name: "stable", plugin: resolve(o.stable) },
  ...o.rust.map((x) => {
    const [name, bin, plugin] = x.split("=");
    return { name, bin: resolve(bin), plugin: resolve(plugin) };
  }),
];
const template = join(out, "template");
const must = async (cmd, args, opts) => {
  const r = await timed(cmd, args, opts);
  if (r.code !== 0) throw Error(`${cmd} ${args.join(" ")}: ${r.stdout.slice(-800)} ${r.stderr.slice(-800)}`);
  return r;
};
await must(NODE, [join(import.meta.dirname, "../gen-project.mjs"), template, String(files)]);
await must("pnpm", ["install", "--silent"], { cwd: template });
await must("git", ["init", "-q", "-b", "main"], { cwd: template });
await must("git", ["add", "-A"], { cwd: template });
await must("git", ["-c", "user.name=bench", "-c", "user.email=bench@example.invalid", "commit", "-qm", "p"], { cwd: template });
const quiet = async () => {
  const hz = 100;
  const cpu = () => cpuJiffies().busy / hz;
  return waitForQuiet(cpu, { maxPct: 6, timeoutMs: 90_000 });
};
const rows = [];
for (const leg of legs) {
  const work = join(out, `work-${leg.name}`);
  for (const d of ["home", "run", "cache", "tmp"]) mkdirSync(join(work, d), { recursive: true, mode: 0o700 });
  const root = join(work, "wt0");
  await must("cp", ["-a", template, root]);
  leg.env = {
    HOME: join(work, "home"),
    PATH: `${dirname(NODE)}:/usr/local/bin:/usr/bin:/bin`,
    XDG_RUNTIME_DIR: join(work, "run"),
    XDG_CACHE_HOME: join(work, "cache"),
    TMPDIR: join(work, "tmp"),
    GIT_NO_REPLACE_OBJECTS: "1",
    ...(leg.bin ? { SQUEAL_RUNNER_HOST: join(leg.plugin, "dist/cli/squeal.mjs") } : {}),
  };
  leg.root = root;
}
const cli = (leg, args, ms = 900_000) =>
  timed(leg.bin ?? join(leg.plugin, "bin/squeal"), args, { env: leg.env, cwd: leg.root, timeoutMs: ms });
const hook = async (leg, wrap = []) => {
  const id = randomUUID();
  const cmd = leg.bin
    ? [leg.bin, "hook", "claude-code", "session-start"]
    : [join(leg.plugin, "hooks/run"), NODE, "--disable-warning=ExperimentalWarning", join(leg.plugin, "dist/session-start.mjs")];
  const [c, ...a] = [...wrap, ...cmd];
  const r = await timed(c, a, {
    cwd: leg.root,
    env: { ...leg.env, CLAUDE_PLUGIN_ROOT: leg.plugin, CLAUDE_PROJECT_DIR: leg.root },
    input: JSON.stringify({
      session_id: id,
      transcript_path: join(leg.env.TMPDIR, `${id}.jsonl`),
      cwd: leg.root,
      permission_mode: "default",
      hook_event_name: "SessionStart",
      source: "startup",
      model: "claude-sonnet-5-5",
    }),
  });
  return { ms: r.ms, code: r.code, out: r.stdout.length, text: r.stdout.slice(0, 260) };
};
async function settled(leg) {
  const end = Date.now() + 900_000;
  let last;
  while (Date.now() < end) {
    const r = await cli(leg, ["status", "--json"]);
    try {
      const s = JSON.parse(r.stdout);
      const f = s.testFileCounts;
      const c = s.code?.coverage;
      last = { f, pending: s.code?.pending, c };
      if (f?.current === files && !f.pending && !f.stale && !f.unknown && s.code.pending === 0 && c?.waitingForRuns === 0 && c.waitingForRecords === 0) return;
    } catch {}
    await sleep(1000);
  }
  throw Error(`${leg.name} not settled ${JSON.stringify(last)}`);
}
const daemon = (leg) => {
  const pids = [];
  for (const p of readdirSync("/proc").filter((x) => /^\d+$/.test(x))) {
    try {
      const cmd = readFileSync(`/proc/${p}/cmdline`, "utf8").replaceAll("\0", " ");
      const env = readFileSync(`/proc/${p}/environ`, "utf8");
      if (env.includes(leg.env.XDG_RUNTIME_DIR)) pids.push([Number(p), cmd.slice(0, 200)]);
    } catch {}
  }
  return pids;
};
const say = (x) => {
  rows.push(x);
  console.log(JSON.stringify(x));
};
for (const leg of legs) {
  await must(leg.bin ?? join(leg.plugin, "bin/squeal"), ["start"], { env: leg.env, cwd: leg.root });
  const full = await cli(leg, ["run", "--all", "--wait", "900000"], 1_000_000);
  await settled(leg);
  say({ leg: leg.name, kind: "full", ms: full.ms, code: full.code });
  for (let i = 0; i < Number(o.rounds); i++) {
    await cli(leg, ["stop"]);
    await sleep(1500);
    const s = await must(leg.bin ?? join(leg.plugin, "bin/squeal"), ["start"], { env: leg.env, cwd: leg.root });
    await settled(leg);
    const q = await quiet();
    for (let n = 0; n < Number(o.calls); n++) {
      say({ leg: leg.name, kind: "start", round: i, n, quiet: q.settled, ...(await hook(leg)) });
      await sleep(n === 0 ? 300 : 700);
    }
    if (i === 0) say({ leg: leg.name, kind: "warm-start", ms: s.ms });
  }
  for (let i = 0; i < 5; i++) say({ leg: leg.name, kind: "version", ms: (await cli(leg, ["--version"])).ms });
  // The same call, traced: the hook alone, then the daemon side.
  await cli(leg, ["stop"]);
  await sleep(1500);
  await cli(leg, ["start"]);
  await settled(leg);
  await quiet();
  const pids = daemon(leg);
  say({ leg: leg.name, kind: "processes", pids });
  for (let i = 0; i < 3; i++) {
    const f = join(out, `hook-${leg.name}-${i}.strace`);
    say({ leg: leg.name, kind: "traced", i, ...(await hook(leg, ["strace", "-f", "-ttt", "-T", "-y", "-s", "160", "-o", f])) });
    await sleep(1000);
  }
  if (leg.bin) {
    const pid = pids.find(([, c]) => !c.includes("node"))?.[0];
    if (pid) {
      const f = join(out, `daemon-${leg.name}.strace`);
      const tr = timed("sudo", ["timeout", "12", "strace", "-f", "-ttt", "-T", "-y", "-s", "160", "-o", f, "-p", String(pid)]);
      await sleep(3000);
      for (let i = 0; i < 2; i++) {
        const at = Date.now() / 1000;
        say({ leg: leg.name, kind: "daemon-traced", at, ...(await hook(leg)) });
        await sleep(1500);
      }
      await tr;
      const pf = join(out, `perf-${leg.name}.data`);
      const pr = timed("sudo", ["perf", "record", "-F", "2000", "-g", "-o", pf, "-p", String(pid), "--", "sleep", "14"]);
      await sleep(2000);
      for (let i = 0; i < 12; i++) await hook(leg);
      const p = await pr;
      const rep = await timed("sudo", ["perf", "report", "-i", pf, "--no-children", "--stdio", "-g", "caller,0.5,callee", "--percent-limit", "1"]);
      writeFileSync(join(out, `perf-${leg.name}.txt`), p.stderr + rep.stdout + rep.stderr);
    }
  }
  await cli(leg, ["stop"]);
}
writeFileSync(join(out, "rows.json"), JSON.stringify(rows, null, 1));
const q = (v, p) => v.sort((a, b) => a - b)[Math.min(v.length - 1, Math.floor(v.length * p))];
const table = ["| leg | first call median | first max | later median | later max | n |", "|---|---|---|---|---|---|"];
for (const leg of legs) {
  const s = rows.filter((r) => r.leg === leg.name && r.kind === "start");
  const a = s.filter((r) => r.n === 0).map((r) => r.ms);
  const b = s.filter((r) => r.n > 0).map((r) => r.ms);
  table.push(`| ${files} ${leg.name} | ${q(a, 0.5)?.toFixed(0)} | ${q(a, 1)?.toFixed(0)} | ${q(b, 0.5)?.toFixed(0)} | ${q(b, 1)?.toFixed(0)} | ${a.length}+${b.length} |`);
}
console.log(table.join("\n"));
if (process.env.GITHUB_STEP_SUMMARY) writeFileSync(process.env.GITHUB_STEP_SUMMARY, `${table.join("\n")}\n`, { flag: "a" });
