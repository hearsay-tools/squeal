// The scorecard's "Used store" section (README, "The used-store cell"). It reads what a leg
// left, also a leg that failed or stopped early, so it takes nothing for granted: a number
// that was not measured says so. Longest and count, never only a mean.
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { quantile } from "./lib.mjs";
import { refused } from "./used-cell.mjs";

const TABLES = {
  store: [
    "worktrees",
    "known_states",
    "state_born",
    "test_file_keys",
    "file_hashes",
    "results",
    "runs",
    "imports",
    "import_files",
    "import_rekeys",
  ],
  code: ["files", "coverage"],
};
const NOT = "not measured";

/** The longest write hold and those over 250 ms, as the backend itself counted them. */
export function ownHolds(cell) {
  if (cell.backend === "ts") {
    const holds = cell.logs?.store.longWriteHoldsMs;
    return holds ? { maxMs: Math.max(0, ...holds), over250ms: holds.length } : null;
  }
  // The last counters that could be read: the daemon may be gone at the stop.
  const stats = [cell.preStop, cell.used?.lastStats, cell.postStop?.at(-1)?.stats, cell.joinStats];
  const writers = Object.values(stats.find((s) => s?.writers)?.writers ?? {});
  if (!writers.length) return null;
  return {
    maxMs: Math.max(...writers.map((w) => w.writeMaxHoldUs ?? 0)) / 1000,
    over250ms: writers.reduce((n, w) => n + (w.writeHoldsOver250ms ?? 0), 0),
  };
}

/** What the scripted sessions of one leg saw, from their rows. */
export function sessionFacts(rows) {
  const starts = rows.filter((r) => r.kind === "hook" && r.hook === "session-start");
  const edits = rows.filter((r) => r.kind === "step" && r.type !== "status");
  const alerts = edits.filter((r) => r.type === "break" || r.type === "fix");
  const ms = (list, key) => list.map((r) => r[key]).filter(Number.isFinite);
  const summary = (values) => ({ p50Ms: quantile(values, 0.5), maxMs: Math.max(...values) });
  const results = ms(
    edits.filter((r) => r.type !== "broad" && r.outcome === "settled"),
    "verdictMs",
  );
  const broad = ms(
    edits.filter((r) => r.type === "broad" && r.outcome === "settled"),
    "verdictMs",
  );
  const pushes = ms(alerts, "pushMs");
  return {
    // The scenario expects text from a session's start and after each break and each fix.
    expected: starts.length + alerts.length,
    silent:
      starts.filter((r) => !r.text?.includes("SQUEAL") || refused(r.text)).length +
      alerts.filter((r) => !r.pushOk).length,
    hooks: rows.filter((r) => r.kind === "hook").length,
    refusedHooks: rows.filter((r) => r.kind === "hook" && (r.code !== 0 || refused(r.text))).length,
    edits: edits.filter((r) => r.type !== "broad").length,
    result: results.length ? { ...summary(results), n: results.length } : null,
    broad: broad.length ? { maxMs: Math.max(...broad), n: broad.length } : null,
    broadEdits: edits.filter((r) => r.type === "broad").length,
    alerts: alerts.length,
    alert: pushes.length ? { ...summary(pushes), n: pushes.length } : null,
  };
}

/**
 * A leg's errors for a reader: the steps' own reasons in full, then the checks of the scripted
 * edits as one count with the first of them. `scores.json` keeps every one (`gateFails`).
 */
export function briefErrors(errors) {
  const edit = /(?:^|: )(?:missing (?:failure|recovery) delivery|wrong or late|missed) /;
  const reasons = errors.filter((e) => !edit.test(e));
  // The leg and the report both check a session; the report's lines have no worktree.
  const checks = errors.filter((e) => edit.test(e) && /^wt\d+: /.test(e));
  const edits = checks.length ? checks : errors.filter((e) => edit.test(e));
  if (edits.length) reasons.push(`${edits.length} failed checks of edits; first: ${edits[0]}`);
  return reasons.map((e) => (e.length > 600 ? `${e.slice(0, 600)} ...` : e));
}

function readLeg(dir, plan, errors) {
  const path = join(dir, "cells", plan.name);
  const file = join(path, "cell.json");
  const leg = { backend: plan.backend, errors: [...errors], cell: null, rows: [] };
  if (existsSync(file)) leg.cell = JSON.parse(readFileSync(file, "utf8"));
  for (let i = 0; i < plan.worktrees; i++) {
    const session = join(path, `session-wt${i}.jsonl`);
    if (!existsSync(session)) continue;
    for (const line of readFileSync(session, "utf8").split("\n")) {
      try {
        if (line) leg.rows.push({ ...JSON.parse(line), wt: i });
      } catch {
        // A killed session can leave half a line; the leg already failed.
      }
    }
  }
  return leg;
}

function facts({ backend, errors, cell, rows }) {
  const used = cell?.used ?? {};
  return {
    backend,
    errors,
    failedStep: used.steps?.find((s) => !s.ok)?.name ?? null,
    before: used.before ?? null,
    firstMessage: used.firstMessage ?? [],
    own: cell ? ownHolds(cell) : null,
    failures: used.lastStats?.writers
      ? { owner: used.lastStats.ownerFailures, cleanup: used.lastStats.cleanupFailures }
      : null,
    kernel: used.locks && !used.locks.error ? used.locks : null,
    reruns: used.reruns ?? null,
    steps: used.steps ?? [],
    sessions: sessionFacts(rows),
  };
}

const s = (ms) => (Number.isFinite(ms) ? `${(ms / 1000).toFixed(ms < 9950 ? 2 : 0)} s` : NOT);
const count = (n) => (n === undefined || n === null ? "-" : n.toLocaleString("en-US"));
const size = (store) =>
  store?.bytes ? `${((store.bytes + (store.wal ?? 0)) / 1e9).toFixed(2)} GB` : NOT;
function first(f, i) {
  const m = f.firstMessage[i];
  if (!m) return NOT;
  const last = m.attempts.at(-1);
  if (m.ms !== null) return `${s(m.ms)} (ask ${m.attempts.length})`;
  return `**none** in ${m.attempts.length} asks; last: ${(last.text ?? last.stderr) || "no text"}`;
}
const timing = (t, of) =>
  `${t ? `p50 ${s(t.p50Ms)}, longest ${s(t.maxMs)}` : "**none**"}; ${of - (t?.n ?? 0)} of ${of} never`;

function table(legs) {
  const row = (label, cellOf) =>
    `| ${label} | ${legs.map((f) => cellOf(f).replace(/\s+/g, " ").replaceAll("|", "\\|")).join(" | ")} |`;
  const both = (f, key, show) => {
    const own = f.own ? show(f.own[key]) : NOT;
    return `${own}; ${f.kernel ? show(f.kernel[key]) : NOT}`;
  };
  return [
    `| | ${legs.map((f) => (f.backend === "ts" ? "TS" : "Rust")).join(" | ")} |`,
    `|---|${legs.map(() => "---").join("|")}|`,
    row("Leg", (f) =>
      f.errors.length ? `**failed**${f.failedStep ? ` at ${f.failedStep}` : ""}` : "correct",
    ),
    ...Object.entries(TABLES).flatMap(([name, tables]) => [
      row(`${name}.sqlite before the start`, (f) => size(f.before?.[name])),
      ...tables.map((t) => row(`${name}.${t} rows`, (f) => count(f.before?.[name]?.rows?.[t]))),
    ]),
    row("First session message, wt0 (known)", (f) => first(f, 0)),
    row("First session message, wt1 (new)", (f) => first(f, 1)),
    row("Longest store lock (own count; seen in the kernel)", (f) => both(f, "maxMs", s)),
    row("Locks over 250 ms (own count; seen in the kernel)", (f) => both(f, "over250ms", count)),
    row("Failures the daemon counts itself (owner; cleanup)", (f) =>
      f.failures ? `${count(f.failures.owner)}; ${count(f.failures.cleanup)}` : NOT,
    ),
    row("Hooks silent where text is expected", (f) =>
      f.sessions.expected ? `${f.sessions.silent} of ${f.sessions.expected}` : NOT,
    ),
    row("Hooks refused or failed", (f) =>
      f.sessions.hooks ? `${f.sessions.refusedHooks} of ${f.sessions.hooks}` : NOT,
    ),
    row("Edit to result", (f) =>
      f.sessions.edits ? timing(f.sessions.result, f.sessions.edits) : NOT,
    ),
    row("Edit to alert", (f) =>
      f.sessions.alerts ? timing(f.sessions.alert, f.sessions.alerts) : NOT,
    ),
    row("Broad edit to the whole result", (f) =>
      f.sessions.broadEdits
        ? `longest ${s(f.sessions.broad?.maxMs)}; ${f.sessions.broadEdits - (f.sessions.broad?.n ?? 0)} of ${f.sessions.broadEdits} never`
        : NOT,
    ),
    row("Test files run at the start, wt0 / wt1", (f) =>
      f.reruns ? f.reruns.map((r) => count(r.runs)).join(" / ") : NOT,
    ),
  ];
}

/** The section's lines and its numbers by leg name; no lines when the run has no used cell. */
export function usedReport(dir, meta, errors) {
  const plans = meta.cells.filter((c) => c.used);
  if (!plans.length) return { lines: [], legs: null };
  const legs = {};
  const lines = [];
  for (const key of new Set(plans.map((c) => `${c.base}, run ${c.rep}`))) {
    const own = plans.filter((c) => `${c.base}, run ${c.rep}` === key);
    for (const c of own) legs[c.name] = facts(readLeg(dir, c, errors[c.name]));
    lines.push("", `## Used store: ${key}`, "", ...table(own.map((c) => legs[c.name])), "");
    for (const c of own)
      for (const error of briefErrors(legs[c.name].errors)) lines.push(`- ${c.name}: ${error}`);
  }
  return { lines, legs };
}
