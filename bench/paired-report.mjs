import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { pairedComparison } from "./compare.mjs";
import { checkEvidence, stores } from "./evidence.mjs";
import { quantile } from "./lib.mjs";
import { checkSession } from "./paired-sessions.mjs";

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
    const errors = [...checkEvidence(c.baseline[i], c, i > 0), ...checkEvidence(c.final[i], c)];
    if (errors.length) throw Error(`wt${i}: ${errors.join(", ")}`);
  }
  if (c.backend === "rust" && !c.shutdown.drained) throw Error("writer drain");
  if (
    c.backend === "ts" &&
    (c.shutdown.length !== c.worktrees || c.shutdown.some((r) => r.code !== 0))
  )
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
  v["store.longWrites"] = c.logs
    ? c.logs.store.longWrites
    : Object.values(c.shutdown.writers).reduce((n, w) => n + w.holdsOver250ms, 0);
  v["store.longWrite.maxMs"] = c.logs
    ? Math.max(0, ...(c.logs.store.longWriteHoldsMs ?? []))
    : Math.max(
        0,
        ...Object.values(c.shutdown.writers).map((w) =>
          w.maxHoldUs > 250000 ? w.maxHoldUs / 1000 : 0,
        ),
      );
  return v;
}
function diagnostic(c) {
  if (c.logs)
    return {
      lockFailures: c.logs.store.lockFailures,
      storeExecutionMs: c.logs.storeProcess.busyMs,
      hookWriteWait: c.logs.hookWriteWait,
      sqliteBusyUs: null,
    };
  const writers = c.shutdown.writers;
  const sum = (k) => Object.values(writers).reduce((n, w) => n + w[k], 0);
  return {
    windows: writerWindows(c),
    sqliteBusyUs: sum("busyUs"),
    busyAttempts: sum("busyAttempts"),
    checkpointBusy: sum("checkpointBusy"),
    committedChanges: sum("committedChanges"),
    waitUs: sum("waitUs"),
    maxHoldUs: Math.max(...Object.values(writers).map((w) => w.maxHoldUs)),
  };
}
function writerWindows(c) {
  let previous = c.before?.writers;
  if (!previous) return null;
  const windows = {};
  for (const [label, writers] of [
    ...c.postStop.map((b) => [`stop+${b.seconds}`, b.stats.writers]),
    ["drain", c.shutdown.writers],
  ]) {
    windows[label] = {};
    for (const name of ["main", "code", "lint"]) {
      const counters = [
        "commits",
        "committedChanges",
        "busyAttempts",
        "busyUs",
        "waitUs",
        "checkpointBusy",
        "holdsOver250ms",
      ];
      windows[label][name] = Object.fromEntries(
        counters.map((k) => [k, writers[name][k] - previous[name][k]]),
      );
    }
    previous = writers;
  }
  return windows;
}
function leg(dir, meta, plan, standard, errors) {
  const path = join(dir, "cells", plan.name);
  const c = json(join(path, "cell.json"));
  errors.push(...c.errors);
  const rows = [];
  for (let i = 0; i < plan.worktrees; i++) {
    const session = readFileSync(join(path, `session-wt${i}.jsonl`), "utf8")
      .trim()
      .split("\n")
      .map((l) => ({ ...JSON.parse(l), wt: i }));
    errors.push(...checkSession(session, meta.steps, c));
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
  return { v, match: JSON.stringify(match), diagnostic: diagnostic(c) };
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
    if (meta.plugins.length === 1 && pair.length === 1 && a.backend === "ts") continue;
    if (
      pair.length !== 2 ||
      pair.some((c) => errors[c.name].length) ||
      a.plugin === b.plugin ||
      (meta.plugins.some((p) => p.backend === "rust") && a.backend === b.backend) ||
      !legs[a.name] ||
      legs[a.name].match !== legs[b.name]?.match
    )
      for (const c of pair)
        errors[c.name].push("missing leg or unmatched clone, keys, work or edits");
  }
}
export function pairedReport(dir, meta, standard, grade) {
  const legs = {},
    gateFails = {},
    values = {},
    scores = {},
    diagnostics = {};
  for (const c of meta.cells) {
    const errors = [];
    gateFails[c.name] = errors;
    try {
      const entry = leg(dir, meta, c, standard, errors);
      legs[c.name] = entry;
      values[c.name] = entry.v;
      diagnostics[c.name] = entry.diagnostic;
    } catch (e) {
      errors.push(e.message);
    }
  }
  matchPairs(meta, legs, gateFails);
  const failed =
    !meta.cells.length || Object.values(gateFails).some((e) => e.length) || !!meta.partial;
  const lines = [
    "# Squeal paired benchmark (squeal-pair/1)",
    "",
    `${meta.plugins.map((p) => p.label).join(" vs ")} · ${meta.profile} · Node ${meta.node} · ${meta.cpuModel}`,
    `Calibration SHA-256 (MiB/s): ${meta.sha256MiBPerS?.map(Math.round).join("/") ?? "unknown"}. Installed: ${JSON.stringify(meta.deps ?? {})}`,
    "",
    `**Correctness: ${failed ? "FAILED" : "PASS"}**`,
    meta.partial ?? "",
  ];
  for (const [name, errors] of Object.entries(gateFails)) {
    if (errors.length) lines.push(`- ${name}: ${errors.join("; ")}`);
    scores[name] = null;
    if (!errors.length) {
      const { score, breaches } = grade(values[name]);
      if (breaches.length) lines.push(`- ${name} outside healthy limits: ${breaches.join("; ")}`);
      scores[name] = score;
      values[name].score = score;
    }
  }
  lines.push(...pairedComparison(meta, values, gateFails), "", "## Diagnostics (not compared)", "");
  for (const [name, d] of Object.entries(diagnostics))
    lines.push(`- ${name}: ${JSON.stringify(d)}`);
  const result = {
    meta,
    correctness: failed ? "failed" : "pass",
    overall: null,
    gateFails,
    scores,
    values,
    diagnostics,
  };
  writeFileSync(
    join(dir, "scores.json"),
    JSON.stringify(result, (_, v) => (v === Infinity ? "late" : v), 2),
  );
  return { ...result, scorecard: lines.join("\n") };
}
