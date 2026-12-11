#!/usr/bin/env node
// The Markdown report of one probe.mjs output directory: one section per run,
// then per scenario the median and range across runs (daemon metrics pooled over
// every daemon of the version's runs), and with two versions the change of the median.
// Also writes <out>/runs/<run>/run.md and <out>/summary.json. With several
// directories (runs of one sandbox from separate probe.mjs invocations, a base
// and a candidate), it reports their runs together, prints to stdout only, and
// writes no file.
//
// Usage: node report.mjs <out> [<out>...]
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const outs = process.argv.slice(2);
const out = outs[0];
const metas = outs.map((d) => JSON.parse(readFileSync(join(d, "meta.json"), "utf8")));
const meta = {
  ...metas[0],
  plugins: metas.flatMap((m) => m.plugins),
  scenarios: [...new Set(metas.flatMap((m) => m.scenarios))],
  sha256MiBPerS: metas.flatMap((m) => m.sha256MiBPerS),
  endedAt: metas.at(-1).endedAt,
};
const single = outs.length === 1;
const MiB = 1024 * 1024;
const f1 = (b) => (b === null || b === undefined || Number.isNaN(b) ? "n/a" : (b / MiB).toFixed(1));
const sum = (xs) => xs.reduce((a, b) => a + (b ?? 0), 0);
const median = (xs) => {
  const v = xs.filter((x) => typeof x === "number").sort((a, b) => a - b);
  if (!v.length) return null;
  const m = Math.floor(v.length / 2);
  return v.length % 2 ? v[m] : (v[m - 1] + v[m]) / 2;
};

/** The store processes' pids of one reading: a store process is a daemon's child, counted once, as a store. */
const storePids = (r) => new Set(r.stores.map((s) => s.pid));

/** The numbers of one daemon reading, bytes; `stores` are pids left out of its children. */
function daemonNumbers(d, stores = new Set()) {
  const c = d.byClass ?? {};
  return {
    pss: d.rollup?.Pss,
    rss: d.rollup?.Rss,
    rssAnon: d.status?.RssAnon,
    v8: c.v8?.anon,
    wasm: c.wasm?.anon,
    glibcMain: c.glibcMain?.anon,
    glibcArena: c.glibcArena?.anon,
    nativeMmap: c.nativeMmap?.anon,
    pssFile: d.rollup?.Pss_File,
    childrenPss: sum((d.children ?? []).filter((x) => !stores.has(x.pid)).map((x) => x.rollup?.Pss)),
    threads: d.status?.Threads,
  };
}
const DAEMON_ROWS = [
  ["pss", "Daemon PSS"],
  ["rss", "Daemon RSS"],
  ["rssAnon", "Daemon RssAnon"],
  ["v8", "  V8 heaps (anon below 0x4000_0000_0000, code range)"],
  ["wasm", "  WebAssembly memory"],
  ["glibcMain", "  glibc main arena ([heap])"],
  ["glibcArena", "  glibc thread arenas"],
  ["nativeMmap", "  other native anon (mmapped malloc chunks, stacks)"],
  ["pssFile", "  file-backed PSS (node binary, libraries)"],
  ["childrenPss", "Daemon's child processes but store processes, PSS"],
];

/** Scenario-level numbers of one reading: store processes and totals. */
function scenarioNumbers(r) {
  const daemons = r.daemons.map((d) => daemonNumbers(d, storePids(r)));
  const storePss = sum(r.stores.map((s) => s.rollup?.Pss));
  const total = sum(daemons.map((d) => d.pss + d.childrenPss)) + storePss;
  return { storePss, stores: r.stores.length, total, perWorktree: total / Math.max(1, daemons.length) };
}
const SCEN_ROWS = [
  ["storePss", "Store processes, PSS"],
  ["total", "Total PSS (daemons, children, store processes)"],
  ["perWorktree", "Total PSS per worktree"],
];

/** PSS of one daemon in the series just before its idle GC and the lowest within 15 s after it. */
function gcStep(run, root) {
  const series = existsSync(join(run.dir, "series.json"))
    ? JSON.parse(readFileSync(join(run.dir, "series.json"), "utf8"))
    : [];
  const gc = run.idleGc?.find((g) => g.root === root)?.gc;
  if (!gc) return { before: null, after: null };
  const before = series.filter((s) => s.t < gc.t).at(-1)?.daemons[root]?.pss ?? null;
  const after = series
    .filter((s) => s.t >= gc.t && s.t <= gc.t + 15_000)
    .map((s) => s.daemons[root]?.pss)
    .filter((x) => typeof x === "number");
  return { before, after: after.length ? Math.min(...after) : null };
}

const runs = outs
  .flatMap((d) =>
    existsSync(join(d, "runs"))
      ? readdirSync(join(d, "runs"))
          .filter((n) => existsSync(join(d, "runs", n, "run.json")))
          .map((n) => ({ ...JSON.parse(readFileSync(join(d, "runs", n, "run.json"), "utf8")), dir: join(d, "runs", n) }))
      : [],
  )
  .filter((r) => r.reading1);

const lines = [];
const p = (s = "") => lines.push(s);
p(`# Idle daemon memory: ${(single ? meta.plugins.map((x) => x.label) : [...new Set(meta.plugins.map((x) => x.version))]).join(" vs ")}`);
p();
if (!single) {
  p(`Runs from ${outs.map((d) => `\`${d.split("/").filter(Boolean).pop()}\``).join(", ")}.`);
  p();
}
p(
  `Machine: ${meta.cpuModel}, BogoMIPS ${meta.bogomips} (family ${meta.family} model ${meta.model}), ${meta.vcpus} vCPU, ${meta.memGiB} GiB, kernel ${meta.kernel}, ${meta.glibc ?? "glibc unknown"}. Node ${meta.node}. SHA-256 ${meta.sha256MiBPerS.map((x) => x.toFixed(0)).join("/")} MiB/s. Started ${meta.startedAt}, ended ${meta.endedAt ?? "running"}.`,
);
p();
p(
  `Reading 1: ${meta.afterGcMs / 1000} s after the last daemon's idle GC following the work; reading 2: ${meta.laterMs / 1000} s after reading 1. MiB; PSS from smaps_rollup, RssAnon from status, classes from smaps (mem.mjs).`,
);
p();

// Summary per scenario.
const summary = {};
for (const sc of meta.scenarios) {
  const versions = [...new Set(runs.filter((r) => r.scenario === sc).map((r) => r.version))];
  if (!versions.length) continue;
  p(`## ${sc}`);
  p();
  const cell = (vals) => {
    const v = vals.filter((x) => typeof x === "number");
    if (!v.length) return "n/a";
    const m = median(v);
    return v.length > 1 ? `${f1(m)} (${f1(Math.min(...v))}–${f1(Math.max(...v))})` : f1(m);
  };
  summary[sc] = {};
  for (const reading of ["reading1", "reading2"]) {
    const head = versions.map((v) => {
      const rs = runs.filter((r) => r.scenario === sc && r.version === v);
      const nd = sum(rs.map((r) => r[reading].daemons.length));
      return `${v} (runs ${rs.length}, daemons ${nd})`;
    });
    const delta = versions.length > 1 ? versions.slice(1).map((v) => `Δ ${v}`) : [];
    p(`### ${reading === "reading1" ? "Reading 1 (idle GC + after-gc)" : "Reading 2 (5 min later)"}`);
    p();
    p(`| MiB, median (range) | ${[...head, ...delta].join(" | ")} |`);
    p(`|---|${[...head, ...delta].map(() => "---:").join("|")}|`);
    const rowOf = (label, valuesFor) => {
      const meds = versions.map((v) => median(valuesFor(v)));
      const deltas = meds.slice(1).map((m) => (m === null || meds[0] === null ? "n/a" : `${m - meds[0] >= 0 ? "+" : ""}${f1(m - meds[0])}`));
      p(`| ${label} | ${[...versions.map((v) => cell(valuesFor(v))), ...deltas].join(" | ")} |`);
      summary[sc][`${reading}.${label.trim()}`] = Object.fromEntries(versions.map((v) => [v, valuesFor(v)]));
    };
    for (const [key, label] of DAEMON_ROWS)
      rowOf(label, (v) =>
        runs.filter((r) => r.scenario === sc && r.version === v).flatMap((r) => r[reading].daemons.map((d) => daemonNumbers(d, storePids(r[reading]))[key])),
      );
    for (const [key, label] of SCEN_ROWS)
      rowOf(label, (v) => runs.filter((r) => r.scenario === sc && r.version === v).map((r) => scenarioNumbers(r[reading])[key]));
    p();
  }
}

// Per run.
p("## Runs");
p();
for (const run of runs) {
  const rl = [];
  const q = (s = "") => rl.push(s);
  q(`### ${run.name}`);
  q();
  const ph = run.phases;
  q(
    `Work ${(ph.work.ms / 1000).toFixed(0)} s${ph.runAll ? `, run --all ${(ph.runAll.ms / 1000).toFixed(0)} s (exit ${ph.runAll.code})` : ""}${ph.sessions ? `, sessions exit ${ph.sessions.map((s) => s.code).join("/")}` : ""}${ph.settle ? `, baseline settled ${ph.settle.settled} in ${(ph.settle.ms / 1000).toFixed(0)} s (waiting for ${ph.settle.waitingFor ?? "nothing"})` : ""}. Daemon node: ${[...new Set(run.daemons.map((d) => d.exe))].join(", ")}.`,
  );
  q();
  q("| Daemon | idle GC after its session | GC line | PSS before GC | after GC | reading 1 | reading 2 |");
  q("|---|---:|---|---:|---:|---:|---:|");
  for (const d of run.daemons) {
    const g = run.idleGc?.find((x) => x.root === d.root);
    const step = gcStep(run, d.root);
    const r1 = run.reading1.daemons.find((x) => x.root === d.root);
    const r2 = run.reading2.daemons.find((x) => x.root === d.root);
    const line = g?.gc ? `${g.gc.text.replace(/\|/g, "/")}${g.beforeOwnEnd ? " (before its session ended)" : ""}` : `none seen${g?.lastBefore ? `; last before the work's end: ${g.lastBefore.text}` : ""}`;
    q(
      `| ${d.root.split("/").pop()} (${d.pid}) | ${g?.secondsAfterWork?.toFixed(0) ?? "n/a"} s | ${line} | ${f1(step.before)} | ${f1(step.after)} | ${f1(r1?.rollup?.Pss)} | ${f1(r2?.rollup?.Pss)} |`,
    );
  }
  const extra = (run.idleGc ?? []).flatMap((g) => g.around.filter((t) => !/^(squeal daemon: )?no tier for/.test(t)).map((t) => `${g.pid}: ${t}`));
  if (extra.length) {
    q();
    q("Other lines within 10 s of the idle GC:");
    q();
    for (const t of extra.slice(0, 20)) q(`- \`${t.slice(0, 300)}\``);
  }
  for (const reading of ["reading1", "reading2"]) {
    const r = run[reading];
    q();
    q(`${reading === "reading1" ? "Reading 1" : "Reading 2"}, MiB:`);
    q();
    q(`| Process | ${DAEMON_ROWS.map(([, l]) => l.trim()).join(" | ")} |`);
    q(`|---|${DAEMON_ROWS.map(() => "---:").join("|")}|`);
    for (const d of r.daemons) {
      const n = daemonNumbers(d, storePids(r));
      q(`| daemon ${d.root.split("/").pop()} | ${DAEMON_ROWS.map(([k]) => f1(n[k])).join(" | ")} |`);
    }
    for (const s of r.stores) {
      const n = daemonNumbers(s);
      q(`| store process ${s.name.split("/").pop()} | ${DAEMON_ROWS.map(([k]) => (k === "childrenPss" ? "" : f1(n[k]))).join(" | ")} |`);
    }
    const sn = scenarioNumbers(r);
    q();
    q(`Total PSS ${f1(sn.total)} MiB; per worktree ${f1(sn.perWorktree)} MiB; store processes ${sn.stores}.`);
  }
  const first = run.reading1.daemons[0];
  if (first?.big?.length) {
    q();
    q(`Anonymous mappings over 1 MiB, daemon ${first.root.split("/").pop()}, reading 1 (first 15 by size):`);
    q();
    q("| Start | Size | Perms | Class | Anon MiB |");
    q("|---|---:|---|---|---:|");
    for (const m of first.big.slice(0, 15)) q(`| ${m.start} | ${f1(m.size)} | ${m.perms} | ${m.cls} | ${f1(m.anon)} |`);
  }
  q();
  if (single) writeFileSync(join(run.dir, "run.md"), `${rl.join("\n")}\n`);
  lines.push(...rl);
}
if (single) writeFileSync(join(out, "summary.json"), `${JSON.stringify(summary, null, 2)}\n`);
console.log(lines.join("\n"));
