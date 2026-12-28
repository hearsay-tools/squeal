import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { mixedIntervals, pairedComparison } from "./compare.mjs";
import { overLimit } from "./edit-limit.mjs";
import { checkEvidence, stores } from "./evidence.mjs";
import { quantile } from "./lib.mjs";
import { checkSession, editHashes } from "./paired-sessions.mjs";
import { diagnostic, writeMetrics } from "./paired-writers.mjs";
import { slowerLegs, unmeasured } from "./used-facts.mjs";
import { briefErrors, usedReport } from "./used-report.mjs";

const json = (file) => JSON.parse(readFileSync(file, "utf8"));
function phases(c, plan) {
  const p = c.phases;
  if (
    c.format !== "squeal-pair/1" ||
    c.backend !== plan.backend ||
    c.worktrees !== plan.worktrees ||
    c.startup?.length !== plan.worktrees ||
    c.files !== plan.files ||
    plan.exit !== 0
  )
    throw Error("wrong backend, shape or exit");
  if (
    !Number.isFinite(p.analysisSettleMs) ||
    p.analysisSettleMs < 0 ||
    p.baselineSettledMs !== c.startup[0].settled - c.startup[0].spawn ||
    !Number.isFinite(p.runAll?.ms)
  )
    throw Error("missing checkpoint or settlement timing");
  successful(c, plan, p);
}
function successful(c, plan, p) {
  if (
    !c.closed ||
    p.startMain?.code !== 0 ||
    p.runAll?.code !== 0 ||
    p.impact?.code !== 0 ||
    !p.storeQuiet?.settled
  )
    throw Error("missing phase or unsuccessful exit");
  if (plan.worktrees === 1 && p.plainVitest?.code !== 0) throw Error("plain Vitest");
  if (
    p.sessions.length !== c.worktrees ||
    p.sessions.some((r) => r.code !== 0) ||
    p.startOthers.length !== c.worktrees - 1 ||
    p.startOthers.some((r) => r.code !== 0)
  )
    throw Error("missing or failed peer/session");
  if (
    plan.postStop &&
    ![120, 420].every((t) =>
      c.postStop.some((p) => p.seconds === t && p.elapsedMs >= t * 1000 - 5 && p.db && p.memory),
    )
  )
    throw Error("missing post-Stop boundary");
}
function proof(c, meta) {
  if (c.profile !== meta.profile || !c.clone || !c.editHashes?.length)
    throw Error("missing profile or edit hashes");
  if (
    c.profile === "oxlint" &&
    (c.preflight?.failure?.outcome !== "fail" || c.preflight?.recovery?.outcome !== "pass")
  )
    throw Error("Oxlint preflight");
  proofStores(c);
}
function proofStores(c) {
  for (const name of stores) {
    if (name === "lint" && c.profile === "default" && c.integrity?.lint?.disabled) continue;
    if (!c.integrity?.[name]?.ok) throw Error(`${name} integrity`);
  }
  for (let i = 0; i < c.worktrees; i++) {
    if (
      !c.baseline[i].keysHash ||
      !c.final[i].keysHash ||
      c.baseline[i].keysHash === c.final[i].keysHash
    )
      throw Error(`wt${i}: no rekey on broad edit`);
    const errors = [
      ...checkEvidence(c.baseline[i], c, i > 0 && !c.used),
      ...checkEvidence(c.final[i], c),
    ];
    if (errors.length) throw Error(`wt${i}: ${errors.join(", ")}`);
  }
  if (c.shutdown.length !== c.worktrees || c.shutdown.some((r) => r.code !== 0))
    throw Error("stop failure");
}
function memory(values, key, m) {
  for (const field of ["rss", "pss", "rssPerRoot", "pssPerRoot"])
    values[`${key}.${field} MiB`] = Number.isFinite(m[field]) ? m[field] / 2 ** 20 : null;
}
function metrics(c, rows, standard) {
  const v = standard(c, rows);
  for (const [label, starts] of [
    ["cold", c.startup.slice(0, 1)],
    ["warm", c.startup.slice(1)],
  ]) {
    if (!starts.length) continue;
    for (const key of ["ready", "returned", "publication", "firstResult", "settled", "quiet"]) {
      const times = starts.map((s) => (Array.isArray(s[key]) ? s[key][1] : s[key]) - s.spawn);
      if (!times.every(Number.isFinite)) throw Error(`missing ${label} ${key}`);
      v[`${label}.${key} ms`] = Math.max(...times);
    }
  }
  memory(v, "peak", c.peak);
  memory(v, "idle", c.idle);
  if (c.foregroundPeak) memory(v, "foreground peak", c.foregroundPeak);
  for (const b of c.postStop) {
    const label = `Stop +${b.seconds}s`;
    memory(v, label, b.memory);
    v[`${label}.observed children`] = b.children;
    if (b.atBoundary) {
      v[`${label}.boundary PSS MiB`] = b.atBoundary.pss / 2 ** 20;
      v[`${label}.boundary RSS MiB`] = b.atBoundary.rss / 2 ** 20;
    }
    for (const name of stores) {
      const db = b.db[name];
      v[`${label}.${name} bytes`] = db.bytes;
      v[`${label}.${name} WAL bytes`] = db.wal;
    }
  }
  const waits = rows.filter((r) => r.kind === "step" && r.type !== "status");
  v["wait.p95 ms"] = quantile(
    waits.map((r) => (r.late ? Infinity : r.ms)),
    0.95,
  );
  v["session.pushRecovery.p50 ms"] = quantile(
    waits.filter((r) => r.type === "fix").map((r) => r.pushMs ?? Infinity),
    0.5,
  );
  v["clone.idle CPU %"] = c.idle.cpuPct;
  v["clone.session CPU s"] = c.sessionCpuS;
  v["clone.session CPU s/root"] = c.sessionCpuS / c.worktrees;
  v["res.cpuPerEdit"] = c.sessionCpuS / c.phases.edits;
  v["cmd.impact.s"] = c.phases.impact.ms / 1000;
  v["res.impact.rss"] = c.phases.impact.peakRssBytes
    ? c.phases.impact.peakRssBytes / 2 ** 20
    : null;
  return { ...v, ...writeMetrics(c) };
}
function leg(dir, meta, plan, standard, errors, intervals) {
  const path = join(dir, "cells", plan.name);
  const c = json(join(path, "cell.json"));
  // Every paired cell samples; only one that differs from 100 ms records how often.
  intervals[plan.name] = c.sampleMs ?? 100;
  errors.push(...c.errors);
  if (plan.used) {
    const missing = unmeasured(c, plan.worktrees).filter((e) => !errors.includes(e));
    // A leg that failed early says why itself; a watcher's failure is a reason of its own.
    errors.push(...(errors.length ? missing.filter((e) => e.startsWith("lock watch")) : missing));
  }
  const rows = [];
  for (let i = 0; i < plan.worktrees; i++) {
    const session = readFileSync(join(path, `session-wt${i}.jsonl`), "utf8")
      .trim()
      .split("\n")
      .map((l) => ({ ...JSON.parse(l), wt: i }));
    errors.push(...checkSession(session, meta.steps, c, i), ...overLimit(session));
    const edits = editHashes(session.filter((r) => r.kind === "step" && r.type !== "status"));
    if (JSON.stringify(edits) !== JSON.stringify(c.editHashes?.[i]))
      errors.push(`wt${i}: mismatched edit log`);
    rows.push(...session);
  }
  phases(c, plan);
  proof(c, meta);
  const v = metrics(c, rows, standard);
  for (const [key, value] of Object.entries(v))
    if ((key.startsWith("notice.") || key === "hook.overTimeout") && value)
      errors.push(`${key}: ${value}`);
  const match = {
    clone: c.clone,
    edits: c.editHashes,
    baseline: c.baseline.map((e) => e.keysHash),
    final: c.final.map((e) => [e.keysHash, e.parts, e.counts, e.lint]),
  };
  const lost = c.final.reduce((n, e) => n + (e.lostCoverage ?? 0), 0);
  // Two versions key alike work by other names: only their edits and counts compare.
  const work = { ...match, baseline: null, final: c.final.map((e) => [e.counts, e.lint]) };
  // Coverage parts compare only between legs that have them all; lost-coverage.mjs.
  const without = { ...match, final: c.final.map((e) => [e.keysHash, e.counts, e.lint]) };
  return {
    v,
    lost,
    match: JSON.stringify(match),
    matchWithoutParts: JSON.stringify(without),
    matchWork: JSON.stringify(work),
    diagnostic: diagnostic(c),
  };
}
/**
 * The harness's own load follows its sampling interval, so legs and repetitions of a cell compare
 * only at one interval. A mix is an error of each of them.
 */
function matchIntervals(meta, intervals, errors) {
  for (const base of new Set(meta.cells.map((c) => c.base))) {
    const cells = meta.cells.filter((c) => c.base === base);
    const mix = mixedIntervals(cells, intervals);
    if (mix) for (const c of cells) errors[c.name].push(`sampled at different intervals: ${mix}`);
  }
}
/** A used-store Rust leg may have no more edits slower than 60 s than its TS leg. */
function matchSlow(dir, meta, errors) {
  for (const [name, reason] of Object.entries(slowerLegs(dir, meta))) errors[name].push(reason);
}
function matchPairs(meta, legs, errors) {
  const pairs = new Map();
  for (const c of meta.cells) {
    const key = `${c.base}/${c.rep}`;
    if (!pairs.has(key)) pairs.set(key, []);
    pairs.get(key).push(c);
  }
  for (const pair of pairs.values()) {
    const [a, b] = pair;
    const versions = new Set(meta.plugins.map((p) => p.version));
    const parts = pair.some((c) => legs[c.name]?.lost) ? "matchWithoutParts" : "match";
    const by = meta.plugins.length === 2 && versions.size === 2 ? "matchWork" : parts;
    if (meta.plugins.length === 1 && pair.length === 1 && a.backend === "ts") continue;
    if (
      pair.length !== 2 ||
      pair.some((c) => errors[c.name].length) ||
      a.plugin === b.plugin ||
      (meta.plugins.some((p) => p.backend === "rust") && a.backend === b.backend) ||
      !legs[a.name] ||
      legs[a.name][by] !== legs[b.name]?.[by]
    )
      for (const c of pair)
        errors[c.name].push("missing leg or unmatched clone, keys, work or edits");
  }
}
/**
 * The errors that speak of each leg itself. The pair check fails both legs: when neither had an
 * error of its own, they differ from each other and neither is shown as correct. A good leg
 * whose peer failed, or was not asked for (`--only`), keeps its own numbers.
 */
function legErrors(meta, own, gateFails) {
  const failed = (c) => own[c.name].length > 0;
  return Object.fromEntries(
    meta.cells.map((c) => {
      const pair = meta.cells.filter((d) => d.base === c.base && d.rep === c.rep);
      return [c.name, meta.only || pair.some(failed) ? own[c.name] : gateFails[c.name]];
    }),
  );
}
export function pairedReport(dir, meta, standard, grade) {
  const legs = {},
    gateFails = {},
    values = {},
    scores = {},
    diagnostics = {},
    intervals = {};
  for (const c of meta.cells) {
    const errors = [];
    gateFails[c.name] = errors;
    try {
      const entry = leg(dir, meta, c, standard, errors, intervals);
      legs[c.name] = entry;
      values[c.name] = entry.v;
      diagnostics[c.name] = entry.diagnostic;
    } catch (e) {
      errors.push(e.message);
    }
  }
  matchIntervals(meta, intervals, gateFails);
  matchSlow(dir, meta, gateFails);
  const own = structuredClone(gateFails);
  matchPairs(meta, legs, gateFails);
  const used = usedReport(dir, meta, legErrors(meta, own, gateFails));
  const failed =
    !meta.cells.length || Object.values(gateFails).some((e) => e.length) || !!meta.partial;
  const lost = Object.values(legs).reduce((n, l) => n + l.lost, 0);
  const pass = lost ? `pass, with ${lost} coverage records lost by stable` : "pass";
  const lines = [
    "# Squeal paired benchmark (squeal-pair/1)",
    "",
    `${meta.plugins.map((p) => p.label).join(" vs ")} · ${meta.profile} · Node ${meta.node} · ${meta.cpuModel}`,
    `Calibration SHA-256 (MiB/s): ${meta.sha256MiBPerS?.map(Math.round).join("/") ?? "unknown"}. Installed: ${JSON.stringify(meta.deps ?? {})}`,
    "",
    `**Correctness: ${failed ? "FAILED" : pass.replace("pass", "PASS")}**`,
    meta.partial ?? "",
  ];
  for (const [name, errors] of Object.entries(gateFails)) {
    const shown = used.legs?.[name] ? briefErrors(errors) : errors;
    if (errors.length) lines.push(`- ${name}: ${shown.join("; ")}`);
    scores[name] = null;
    if (!errors.length) {
      const { score, breaches } = grade(values[name]);
      if (breaches.length) lines.push(`- ${name} outside healthy limits: ${breaches.join("; ")}`);
      scores[name] = score;
      values[name].score = score;
    }
  }
  lines.push(...used.lines);
  lines.push(
    ...pairedComparison(meta, values, gateFails, intervals),
    "",
    "## Diagnostics (not compared)",
    "",
  );
  for (const [name, d] of Object.entries(diagnostics))
    lines.push(`- ${name}: ${JSON.stringify(d)}`);
  const result = {
    meta,
    correctness: failed ? "failed" : pass,
    overall: null,
    gateFails,
    scores,
    values,
    diagnostics,
    ...(used.legs && { used: used.legs }),
  };
  writeFileSync(
    join(dir, "scores.json"),
    JSON.stringify(result, (_, v) => (v === Infinity ? "late" : v), 2),
  );
  return { ...result, scorecard: lines.join("\n") };
}
