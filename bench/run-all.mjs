#!/usr/bin/env node
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { cpus, freemem, totalmem } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
// Runs the whole benchmark on this machine: machine facts and calibration,
// one installed template project per size, then every cell in order, then
// the scorecard. Meant for a fresh boat.dev sandbox (see boat-run.sh), but it
// runs on any Linux machine with Node >= 22.19, pnpm, git and sqlite3.
//
// Usage: node run-all.mjs --plugin <squeal claude-code plugin dir> --out <dir>
//          [--cells ref,size-s,...] [--steps 24] [--repeat N]
import { buildPair, pairBudget } from "./build-pair.mjs";
import { assertSupported, dependencies, timed } from "./lib.mjs";
import { calibrate } from "./machine.mjs";
import { makeStore, prepareTemplates, recordMachine, runLeg, templateKey } from "./run-leg.mjs";
import { USED_CASES } from "./used-project.mjs";

export { recordMachine, templateKey };
export const CELLS = [
  { name: "ref", files: 500, worktrees: 1, load: 0 },
  { name: "size-s", files: 100, worktrees: 1, load: 0 },
  { name: "size-l", files: 2000, worktrees: 1, load: 0 },
  { name: "wt-3", files: 500, worktrees: 3, load: 0 },
  { name: "wt-6", files: 500, worktrees: 6, load: 0 },
  { name: "load-50", files: 500, worktrees: 1, load: 50 },
  { name: "load-100", files: 500, worktrees: 1, load: 100 },
  { name: "stress", files: 500, worktrees: 6, load: 100 },
  // Store age (age-store.mjs): the reference cell on a store with a week of history.
  // 70 rounds: Squeal's own week of results per test file, at 500 test files (about 1.7 GB).
  // 326 rounds: the loaded_modules row count of Squeal's own store, 7.2 GB on 2026-11-20.
  { name: "store-1.7g", files: 500, worktrees: 1, load: 0, ageRounds: 70 },
  { name: "store-7g", files: 500, worktrees: 1, load: 0, ageRounds: 326 },
  // Churn: the 7g store with history over 8 days, so about one day is past retention,
  // and the marks of the last prune and integrity check cleared: the restart checks
  // the whole file and the first prune deletes a day of history, as after a day away.
  { name: "churn", files: 500, worktrees: 1, load: 0, ageRounds: 326, spanDays: 8, churn: true },
  // An aged store with 3 active worktrees, where lock time lands on the other worktrees.
  { name: "store-7g-wt3", files: 500, worktrees: 3, load: 0, ageRounds: 326 },
  // Row 022-10: the upgrade from 0.1.586 or older. As store-7g-wt3, but every aged key has a
  // module list (loaded_modules), which a release from 0.1.591 deletes once, in prune slices.
  { name: "store-7g-upgrade", files: 500, worktrees: 3, load: 0, ageRounds: 326, lists: "7d" },
  // Issue 261: mid-session, the worktree brings in a commit that changes 125 of 500 modules.
  // ff: nobody ran that commit; ff-known: another worktree ran it first (as a base branch's CI
  // would), so the shared store holds its results; ff-load50: cold on a half-busy machine;
  // ff-rebase: the agent commits its own edits and rebases onto it.
  { name: "ff", files: 500, worktrees: 1, load: 0, ff: "cold" },
  { name: "ff-known", files: 500, worktrees: 1, load: 0, ff: "known" },
  // ff-ci: the incoming commit's results come from CI through spec 018 (ci record, ci export,
  // squeal import), not from a sibling worktree.
  { name: "ff-ci", files: 500, worktrees: 1, load: 0, ff: "ci" },
  { name: "ff-load50", files: 500, worktrees: 1, load: 50, ff: "cold" },
  { name: "ff-rebase", files: 500, worktrees: 1, load: 0, ff: "cold", ffMode: "rebase" },
  // Row 025-08: a real repository's scale for `status` reads: 2,000 test files of 10 cases
  // (20,000 checks) and 30 helper functions per module (about 62,000 functions). Opt-in: not in
  // @all, only by name or @scale (OPT_IN below); its full run alone is about 300 CPU-seconds.
  { name: "scale-real", files: 2000, worktrees: 1, load: 0, cases: 10, functions: 30 },
  // Row 032-560: a store with a real repository's history (used-store.mjs), for the TS and Rust
  // pair; wt0 is known to the store, wt1 is new. Opt-in: only by name or @used. The small one
  // proves the harness in minutes; its numbers are not a measurement.
  { name: "used-store", files: 2550, worktrees: 2, load: 0, cases: USED_CASES, used: "full" },
  { name: "used-store-small", files: 60, worktrees: 2, load: 0, cases: USED_CASES, used: "small" },
  // Row 032-1031, temporary: one factor at a time.
  { name: "used-one", files: 2550, worktrees: 1, load: 0, cases: USED_CASES, used: "full" },
  { name: "used-young", files: 2550, worktrees: 2, load: 0, cases: USED_CASES, used: "small" },
  { name: "used-young-one", files: 2550, worktrees: 1, load: 0, cases: USED_CASES, used: "small" },
  // The same store without the file names of another system: a backend that fails on those
  // (beta.20, 032-546) stops early on used-store and never reaches its large writes.
  {
    name: "used-store-plain",
    files: 2550,
    worktrees: 2,
    load: 0,
    cases: USED_CASES,
    used: "full",
    oddNames: false,
  },
];
/** Cells a plain run and `@all` leave out; name them or their group. */
export const OPT_IN = new Set(["scale-real", "used-store", "used-store-small", "used-store-plain", "used-one", "used-young", "used-young-one"]);

/**
 * Named groups for `--cells`: `@<group>` stands for its cells, and groups and
 * cells mix (`--cells @worktrees,churn`). An axis group varies one factor from
 * `ref`; an area group holds the cells a kind of change is most likely to move,
 * for a first, cheaper check before the full run (README, "Subsets first").
 */
export const GROUPS = {
  // Axes: one factor at a time, with ref as the fixed point.
  size: ["size-s", "ref", "size-l"],
  worktrees: ["ref", "wt-3", "wt-6"],
  load: ["ref", "load-50", "load-100"],
  store: ["ref", "store-1.7g", "store-7g", "churn"],
  lists: ["store-7g", "store-7g-wt3", "store-7g-upgrade"],
  ff: ["ff", "ff-known", "ff-ci", "ff-load50", "ff-rebase"],
  // Areas: where a change of that kind shows first.
  quick: ["ref", "wt-3"],
  hooks: ["ref", "wt-3", "stress"],
  contention: ["wt-3", "wt-6", "stress", "store-7g-wt3"],
  scheduler: ["ref", "wt-3", "load-50", "size-l"],
  // Real repository scale (opt-in): size-l's file count, 10 cases and 30 functions per file.
  scale: ["size-l", "scale-real"],
  // A large used store (opt-in, paired runs only): 5 GB of history made before the cell starts.
  used: ["used-store"],
  all: [],
};
GROUPS.all = CELLS.filter((c) => !OPT_IN.has(c.name)).map((c) => c.name);
export function selectCells(spec) {
  if (!spec) return CELLS.filter((c) => !OPT_IN.has(c.name));
  const names = new Set();
  for (const part of spec.split(",")) {
    const group = part.startsWith("@") ? GROUPS[part.slice(1)] : null;
    if (part.startsWith("@") && !group)
      throw new Error(`no cell group ${part}; groups: ${Object.keys(GROUPS).join(", ")}`);
    for (const n of group ?? [part]) {
      if (!CELLS.some((c) => c.name === n)) throw new Error(`no cell ${n}`);
      names.add(n);
    }
  }
  return CELLS.filter((c) => names.has(c.name));
}
// Also called by boat-run before allocating a sandbox. Expand groups here,
// rather than keeping a second, incomplete list of aliases in the shell.
export function profiledCells(spec) {
  const chosen = selectCells(spec || "ref,wt-3,wt-6");
  for (const c of chosen) assertSupported(c);
  return chosen;
}
/** The cells of a run, or an error for one that this kind of run cannot measure. */
export function chosenCells(spec, { profiled, profile = "default" }) {
  const chosen = profiled ? profiledCells(spec) : selectCells(spec);
  const used = chosen.find((c) => c.used);
  if (used && (!profiled || profile !== "default"))
    throw Error(`${used.name} runs only in the default profile with --rust or --post-stop-idle`);
  return chosen;
}
/**
 * The backends a run measures. `--only` leaves one leg out of a used-store pair, for a question
 * about that leg alone; the store is made all the same, and the pair check fails, as it must.
 */
export function measuredPlugins(plugins, only, chosen) {
  if (!only) return plugins;
  const one = plugins.filter((p) => p.backend === only);
  if (plugins.length !== 2 || one.length !== 1 || !chosen.every((c) => c.used))
    throw Error("--only ts|rust takes one leg of a --rust run of used-store cells");
  return one;
}
/** Runs per cell and version when --repeat is not given: 3 for a paired run (row 025-27), else 1. */
export function defaultRepeat(versions) {
  return versions > 1 ? 3 : 1;
}

export function schedule(chosen, plugins, repeat, profile = "default") {
  const paired = plugins.length > 1;
  if (!Number.isSafeInteger(repeat) || repeat < 1) throw Error("invalid repeat");
  if (profile === "oxlint" || plugins.some((p) => p.backend === "rust"))
    for (const c of chosen) assertSupported(c);
  // Names: `<cell>`, `<cell>@<version>` when paired, `-r<n>` added when repeated. Never `#`:
  // the name is a folder in the project's path, and Vite cuts a path at `#` (2026-11-20: every test failed to load).
  return chosen.flatMap((c, i) =>
    Array.from({ length: repeat }, (_, k) => {
      const order = (i + k) % 2 === 0 ? plugins : [...plugins].reverse();
      return order.map((p) => ({
        ...c,
        profile,
        backend: p.backend,
        name: `${c.name}${paired ? `@${p.label}` : ""}${repeat > 1 ? `-r${k + 1}` : ""}`,
        base: c.name,
        plugin: p.label,
        rep: k + 1,
      }));
    }).flat(),
  );
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) await main();

/** The whole run: machine facts, templates, every chosen cell, the scorecard. */
async function main() {
  process.umask(0o077);
  process.env.GIT_NO_REPLACE_OBJECTS = "1";
  const o = options(process.argv.slice(2));
  const profiled = !!(o.rust || o["post-stop-idle"] || o.profile === "oxlint");
  const out = resolve(o.out);
  mkdirSync(out, { recursive: true });
  const chosen = chosenCells(o.cells, { profiled, profile: o.profile });
  const plugins = descriptors(o, profiled);
  const binaryArgs = o.rust ? buildPair(o, plugins) : [];
  const pairedWork = profiled ? join(mkdtempSync(`${out}-pair-`), "leg") : null;
  const repeat = Number(o.repeat ?? defaultRepeat(plugins.length));
  const measured = new Set(measuredPlugins(plugins, o.only, chosen).map((p) => p.label));
  const cells = schedule(chosen, plugins, repeat, o.profile).filter((c) => measured.has(c.plugin));
  for (const c of cells) c.postStop = !!o["post-stop-idle"] || (profiled && c.base === "wt-3");
  const meta = metadata(o, plugins, repeat, cells, profiled);
  save(out, meta);
  const templates = await prepareTemplates(out, o, meta, log);
  save(out, meta);
  await run({ o, meta, out, plugins, pairedWork, binaryArgs, templates });
  rmSync(`${out}-made`, { recursive: true, force: true });
  if (meta.partial) writeFileSync(join(out, "PARTIAL"), `${meta.partial}\n`);
  meta.endedAt = new Date().toISOString();
  save(out, meta);
  const s = await timed(process.execPath, [join(import.meta.dirname, "summarize.mjs"), out]);
  if (s.code !== 0) throw Error(s.stderr);
  writeFileSync(join(out, "scorecard.md"), s.stdout);
  console.log(s.stdout + s.stderr);
  // A pass can say what it excepts (lost-coverage.mjs).
  if (
    profiled &&
    !JSON.parse(readFileSync(join(out, "scores.json"))).correctness.startsWith("pass")
  )
    process.exitCode = 1;
}
function log(m) {
  console.log(`[${new Date().toISOString()}] ${m}`);
}
function save(out, meta) {
  const file = join(out, "meta.json");
  writeFileSync(`${file}.tmp`, `${JSON.stringify(meta, null, 2)}\n`);
  renameSync(`${file}.tmp`, file);
}
function options(args) {
  const rust = args.indexOf("--rust");
  if (rust >= 0 && (!args[rust + 1] || args[rust + 1].startsWith("--")))
    args.splice(rust + 1, 0, ".");
  const { values: o } = parseArgs({
    args,
    options: {
      // Repeat --plugin to compare versions on one machine: every cell runs once per
      // plugin, in alternating order (A B, then B A), so they share the CPU and its drift.
      rust: { type: "string" },
      archive: { type: "string" },
      "ts-sha": { type: "string" },
      deadline: { type: "string" },
      "post-stop-idle": { type: "boolean" },
      profile: { type: "string", default: "default" },
      plugin: { type: "string", multiple: true },
      out: { type: "string" },
      cells: { type: "string" },
      steps: { type: "string", default: "24" },
      // Run each cell (and each version of it) this many times, to see run-to-run noise.
      // Default 3 for a paired run, so the comparison can tell a change from the spread; 1 otherwise.
      repeat: { type: "string" },
      only: { type: "string" },
    },
  });
  dependencies(o.profile);
  return o;
}
function descriptors(o, profiled) {
  const plugins = o.plugin.map((dir) => {
    const version = JSON.parse(readFileSync(join(dir, "package.json"), "utf8")).version;
    return { dir: resolve(dir), version, label: version, backend: profiled ? "ts" : undefined };
  });
  for (const [i, p] of plugins.entries()) {
    if (plugins.some((q, j) => j !== i && q.version === p.version))
      p.label = `${p.version}-${i + 1}`;
  }

  if (profiled && plugins.length > 2) throw Error("use at most two plugins in a profiled run");
  return plugins;
}
function metadata(o, plugins, repeat, cells, profiled) {
  // Machine facts and a single-thread calibration (SHA-256 over 1 MiB for 3 s), three times.
  const meta = {
    startedAt: new Date().toISOString(),
    format: profiled ? "squeal-pair/1" : undefined,
    profile: o.profile,
    only: o.only,
    steps: Number(o.steps),
    squealVersion: plugins.map((p) => (o.rust ? p.label : p.version)).join(" vs "),
    plugins: plugins.map(({ dir, ...info }) => info),
    repeat,
    node: process.version,
    cpuModel: cpus()[0]?.model,
    vcpus: cpus().length,
    memGiB: +(totalmem() / 2 ** 30).toFixed(1),
    freeMemGiB: +(freemem() / 2 ** 30).toFixed(1),
    sha256MiBPerS: [calibrate(), calibrate(), calibrate()],
    loadavgAtStart: readFileSync("/proc/loadavg", "utf8").trim(),
    cells,
  };
  log(
    `machine ${meta.cpuModel} x${meta.vcpus}, sha256 ${meta.sha256MiBPerS.map((x) => x.toFixed(0)).join("/")} MiB/s`,
  );
  return meta;
}
async function run(ctx) {
  const { o, meta, out } = ctx;
  const { cells } = meta;
  const elapsed = new Map();
  const legs = o.only ? 1 : 2;
  let start;
  for (const [i, c] of cells.entries()) {
    if (o.rust && i % legs === 0) {
      start = Date.now();
      if (start + pairBudget(c, elapsed.get(c.base)) >= Number(o.deadline) * 1000) {
        meta.partial = `Insufficient TTL for ${c.name}`;
        break;
      }
    }
    if (c.used) {
      try {
        await makeStore(ctx, c, log);
      } catch (error) {
        meta.partial = error.message;
        break;
      }
    }
    const code = await runLeg(ctx, c, log);
    if (o.rust && i % legs === legs - 1)
      elapsed.set(c.base, Math.max(Date.now() - start, elapsed.get(c.base) ?? 0));
    save(out, meta);
    // A used-store leg that failed is a result: the other leg still runs, unless the failed one
    // left its work folder, which the next leg needs. The scorecard reports the failure.
    if (meta.format && code !== 0 && !(c.used && !existsSync(ctx.pairedWork))) {
      meta.partial = `failed ${c.name} exit ${code}`;
      break;
    }
  }
}
