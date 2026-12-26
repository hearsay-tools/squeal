// Temporary (032-1018): the edits of the benchmark's session, stable beside the Rust binaries.
// As start.mjs; the last edit of the session, which touches every test, is not waited for.
import { cpSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { parseArgs } from "node:util";
import { sleep, timed } from "../lib.mjs";
import { reach } from "../module-tree.mjs";

const { values: o } = parseArgs({
  options: {
    files: { type: "string" },
    out: { type: "string" },
    stable: { type: "string" },
    rust: { type: "string", multiple: true, default: [] },
    steps: { type: "string", default: "40" },
    seed: { type: "string", default: "1" },
    coverage: { type: "string", default: "on" },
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
await must("git", ["add", "-A"], { cwd: template });
await must("git", ["-c", "user.name=bench", "-c", "user.email=bench@example.invalid", "commit", "-qm", "p"], { cwd: template });
if (Number(o.seed) % 2 === 0) legs.reverse();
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
/** CPU seconds of the leg's processes, with those of their ended children. */
const cpu = (leg) =>
  daemon(leg).reduce((sum, [pid]) => {
    try {
      const f = readFileSync(`/proc/${pid}/stat`, "utf8").split(") ")[1].split(" ");
      return sum + (Number(f[11]) + Number(f[12]) + Number(f[13]) + Number(f[14])) / 100;
    } catch {
      return sum;
    }
  }, 0);
async function idle(leg, kind) {
  const [before, at] = [cpu(leg), performance.now()];
  await sleep(60_000);
  const pct = ((cpu(leg) - before) * 100_000) / (performance.now() - at);
  rows.push({ leg: leg.name, kind, pct });
  console.log(leg.name, kind, `${pct.toFixed(2)}% of a core`);
}
for (const leg of legs) {
  const bin = leg.bin ?? join(leg.plugin, "bin/squeal");
  await must(bin, ["start"], { env: leg.env, cwd: leg.root });
  const full = await cli(leg, ["run", "--all", "--wait", "900000"], 1_000_000);
  await settled(leg);
  rows.push({ leg: leg.name, kind: "full", ms: full.ms, code: full.code });
  console.log(leg.name, "full", full.ms);
  await idle(leg, "idle-first");
  const file = join(out, `session-${leg.name}.jsonl`);
  const before = cpu(leg);
  const args = [join(import.meta.dirname, "../session.mjs"), "--root", leg.root, "--plugin", leg.plugin, "--files", String(files)];
  args.push("--seed", o.seed, "--steps", o.steps, "--out", file, "--broad-wait", "1000", "--backend", leg.bin ? "rust" : "ts");
  if (leg.bin) args.push("--squeal-bin", leg.bin);
  const r = await timed(NODE, args, { env: leg.env, cwd: leg.root, timeoutMs: 3_000_000 });
  rows.push({ leg: leg.name, kind: "session", code: r.code, cpu: cpu(leg) - before });
  if (r.code !== 0) console.log(r.stderr.slice(-2000));
  for (const line of readFileSync(file, "utf8").trim().split("\n")) {
    const x = JSON.parse(line);
    if (x.kind !== "step") continue;
    const tests = x.module === undefined ? null : [...reach(x.module, files)].length;
    rows.push({ leg: leg.name, kind: "step", type: x.type, step: x.step, tests, t: x.t, verdictMs: x.verdictMs, pushMs: x.pushMs, statusMs: x.statusMs, correct: x.correct });
  }
  cpSync(join(leg.root, ".git/squeal/logs"), join(out, `logs-${leg.name}`), { recursive: true });
  await cli(leg, ["stop"]);
}
writeFileSync(join(out, "rows.json"), JSON.stringify(rows, null, 1));
const q = (v, p) => v.sort((a, b) => a - b)[Math.min(v.length - 1, Math.ceil(v.length * p) - 1)]?.toFixed(0);
const table = ["| leg | edits | median | p95 | max | 25-file edits: median | max | push median | idle % | session CPU s | run --all s | wrong or late |", "|---|---|---|---|---|---|---|---|---|---|---|---|"];
for (const { name } of legs) {
  const of = (kind) => rows.filter((r) => r.leg === name && r.kind === kind);
  const e = of("step").filter((r) => r.tests !== null);
  const all = e.map((r) => r.verdictMs);
  const wide = e.filter((r) => r.tests >= 20).map((r) => r.verdictMs);
  const push = e.filter((r) => r.pushMs).map((r) => r.pushMs);
  table.push(`| ${files} cov ${o.coverage} ${name} | ${all.length} | ${q(all, 0.5)} | ${q(all, 0.95)} | ${q(all, 1)} | ${q(wide, 0.5)} (${wide.length}) | ${q(wide, 1)} | ${q(push, 0.5)} | ${of("idle-first")[0].pct.toFixed(2)} | ${of("session")[0].cpu.toFixed(0)} | ${(of("full")[0].ms / 1000).toFixed(0)} | ${e.filter((r) => !r.correct).length} |`);
}
console.log(table.join("\n"));
if (process.env.GITHUB_STEP_SUMMARY) writeFileSync(process.env.GITHUB_STEP_SUMMARY, `${table.join("\n")}\n`, { flag: "a" });
