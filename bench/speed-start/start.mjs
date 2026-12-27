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
    rounds: { type: "string", default: "4" },
    calls: { type: "string", default: "8" },
    coverage: { type: "string", default: "on" },
    asleep: { type: "boolean", default: false },
    profile: { type: "boolean", default: false },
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
if (o.coverage === "off") writeFileSync(join(template, "squeal.config.json"), '{"coverage":{"enabled":false}}\n');
await must("pnpm", ["install", "--silent"], { cwd: template });
await must("git", ["init", "-q", "-b", "main"], { cwd: template });
await must("git", ["config", "maintenance.auto", "false"], { cwd: template });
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
  return { ms: r.ms, code: r.code, out: r.stdout.length, text: r.stdout.slice(0, 900) };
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
      if (f?.current === files && !f.pending && !f.stale && !f.unknown && (o.coverage === "off" || (s.code.pending === 0 && c?.waitingForRuns === 0 && c.waitingForRecords === 0))) return;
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
async function profile(leg, name, calls = 20, gap = 100) {
  const pid = daemon(leg).find(([, c]) => !c.includes("node"))?.[0];
  const data = join(out, `perf-${leg.name}-${name}.data`);
  const rec = timed("sudo", ["perf", "record", "-F", "4000", "--call-graph", "fp", "-o", data, "-p", String(pid), "--", "sleep", String(4 + Math.ceil((calls * (gap + 600)) / 1000))]);
  await sleep(2000);
  for (let i = 0; i < calls; i++) {
    say({ leg: leg.name, kind: `profiled-${name}`, at: Date.now(), ...(await hook(leg)) });
    await sleep(gap);
  }
  await rec;
  await timed("sudo", ["sh", "-c", `perf script -i ${data} -F comm,tid,time,ip,sym | gzip > ${data}.script.gz`]);
}
const say = (x) => {
  rows.push(x);
  console.log(JSON.stringify(x));
};
for (const leg of legs) {
  await must(leg.bin ?? join(leg.plugin, "bin/squeal"), ["start"], { env: leg.env, cwd: leg.root });
  const full = await cli(leg, ["run", "--all", "--wait", "900000"], 1_000_000);
  await settled(leg);
  say({ leg: leg.name, kind: "full", ms: full.ms, code: full.code });
  // The test hosts close 120 s after the last work. None of these starts may open one.
  if (o.asleep) {
    await must("git", ["update-index", "-q", "--refresh"], { cwd: leg.root });
    const hosts = () => daemon(leg).filter(([, c]) => c.includes("node")).length;
    const open = hosts();
    for (let i = 0; i < 2; i++) {
      await sleep(i === 0 ? 140_000 : 40_000);
      for (let n = 0; n < 8; n++) {
        const before = hosts();
        const r = await hook(leg);
        await sleep(700);
        say({ leg: leg.name, kind: "asleep", round: i, n, open, before, after: hosts(), confirmed: /run on the files as they are now/.test(r.text), ...r });
      }
    }
    await cli(leg, ["stop"]);
    continue;
  }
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
  // The copy made every index entry stale, so git reads each file again. A user's clone is fresh.
  if (leg.bin && o.profile) await profile(leg, "stale");
  await must("git", ["update-index", "-q", "--refresh"], { cwd: leg.root });
  await quiet();
  for (let n = 0; n < 15; n++) {
    say({ leg: leg.name, kind: "fresh-index", n, ...(await hook(leg)) });
    await sleep(600);
  }
  if (leg.bin && o.profile) await profile(leg, "fresh");
  // What a hook read is dropped after 30 s without one: the start of a user who was away.
  for (let n = 0; n < 6; n++) {
    await sleep(36_000);
    say({ leg: leg.name, kind: "rested", n, ...(await hook(leg)) });
  }
  if (leg.bin && o.profile) await profile(leg, "rested", 4, 36_000);
  await cli(leg, ["stop"]);
}
writeFileSync(join(out, "rows.json"), JSON.stringify(rows, null, 1));
const q = (v, p) => v.sort((a, b) => a - b)[Math.min(v.length - 1, Math.floor(v.length * p))];
const fr = (leg) => rows.filter((r) => r.leg === leg.name && r.kind === "fresh-index").map((r) => r.ms);
const rested = (leg) => rows.filter((r) => r.leg === leg.name && r.kind === "rested").map((r) => r.ms);
if (o.asleep)
  for (const leg of legs) {
    const s = rows.filter((r) => r.leg === leg.name && r.kind === "asleep");
    const m = (f) => q(s.filter(f).map((r) => r.ms), 0.5)?.toFixed(0);
    console.log(`| ${files} cov ${o.coverage} ${leg.name} | first after the rest ${s.filter((r) => r.n === 0).map((r) => r.ms.toFixed(0))} | later median ${m((r) => r.n > 0)} | confirmed ${s.filter((r) => r.confirmed).length} of ${s.length} | node processes ${s[0].open} open, ${Math.max(...s.map((r) => r.before))} before, ${Math.max(...s.map((r) => r.after))} after |`);
  }
const table = ["| leg | first call median | first max | later median | later max | n | fresh index median | after 36 s of rest median | max |", "|---|---|---|---|---|---|---|---|---|"];
for (const leg of legs) {
  const s = rows.filter((r) => r.leg === leg.name && r.kind === "start");
  const a = s.filter((r) => r.n === 0).map((r) => r.ms);
  const b = s.filter((r) => r.n > 0).map((r) => r.ms);
  table.push(`| ${files} cov ${o.coverage} ${leg.name} | ${q(a, 0.5)?.toFixed(0)} | ${q(a, 1)?.toFixed(0)} | ${q(b, 0.5)?.toFixed(0)} | ${q(b, 1)?.toFixed(0)} | ${a.length}+${b.length} | ${q(fr(leg), 0.5)?.toFixed(0)} | ${q(rested(leg), 0.5)?.toFixed(0)} | ${q(rested(leg), 1)?.toFixed(0)} |`);
}
console.log(table.join("\n"));
if (process.env.GITHUB_STEP_SUMMARY) writeFileSync(process.env.GITHUB_STEP_SUMMARY, `${table.join("\n")}\n`, { flag: "a" });
