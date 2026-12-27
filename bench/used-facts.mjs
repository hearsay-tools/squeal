// What one used-store leg left, also a leg that failed or stopped early: its cell.json, its
// sessions and its daemons' logs. It takes nothing for granted: a file that cannot be read gives
// its reason and hides neither the others nor the other leg.
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { limitsOf, slowEdits, USUAL_MS } from "./edit-limit.mjs";
import { quantile } from "./lib.mjs";
import { UNSETTLED } from "./lost-coverage.mjs";
import { daemonsOf, refused } from "./used-cell.mjs";

/** The Rust counters a leg left, last first: the daemon may be gone at the stop. */
const rustStats = (cell) =>
  [cell.preStop, cell.used?.lastStats, cell.postStop?.at(-1)?.stats, cell.joinStats].filter(
    (s) => s?.writers,
  );

/** Every hold over 250 ms that a TS daemon's log names. */
function tsHolds(logs) {
  const line = /long write: (\w+)\.sqlite write lock held (\d+) ms by (.+); (\d+) rows written/g;
  return [...logs.matchAll(line)].map(([, store, ms, by, rows]) => ({
    store,
    ms: Number(ms),
    by,
    rows: Number(rows),
  }));
}

/** What the lock watcher saw, with the ten longest holds; cell.json keeps each over 250 ms. */
const kernelHolds = (locks) => (locks ? { ...locks, longest: locks.longest?.slice(0, 10) } : null);

/**
 * What a used-store leg must have measured to be correct: each number the scorecard shows for
 * it. Reasons, none when all are there. A lock watcher that failed always gives its reason.
 */
export function unmeasured(cell, worktrees) {
  const { before, firstMessage = [], listed = [], locks } = cell.used ?? {};
  const all = (list) => list.length === worktrees && list.every((x) => Number.isFinite(x?.ms));
  if (locks?.error) return [`lock watch: ${locks.error}`];
  return [
    !(locks?.samples > 0) && "store locks not watched",
    !ownHolds(cell) && "own lock counts not measured",
    !(before?.store?.bytes > 0 && before.code?.bytes > 0) && "store not measured before the start",
    !all(firstMessage) && "first session message not measured",
    !all(listed) && "listing of the test files not measured",
  ].filter(Boolean);
}

/**
 * The longest write holds that have a name, longest first: which write kept the others out.
 * TS names each hold over 250 ms in its log; a Rust writer keeps the last 16 of them.
 */
export function namedHolds(cell, logs = "") {
  const holds = cell.backend === "ts" ? tsHolds(logs) : [];
  if (cell.backend !== "ts") {
    const seen = new Set();
    for (const stats of rustStats(cell))
      for (const [writer, w] of Object.entries(stats.writers))
        for (const h of w.recentHolds ?? []) {
          const id = `${writer} ${h.kind} ${h.holdUs}`;
          if (h.mode === "deferred" || seen.has(id)) continue;
          seen.add(id);
          const by = `${h.kind}${h.rollback ? " (rolled back)" : ""}`;
          holds.push({
            store: writer === "main" ? "store" : writer,
            ms: h.holdUs / 1000,
            by,
            rows: h.changes,
          });
        }
  }
  return holds.sort((a, b) => b.ms - a.ms).slice(0, 5);
}

/** The longest write hold and those over 250 ms, as the backend itself counted them. */
export function ownHolds(cell, logs = "") {
  if (cell.backend === "ts") {
    // Without a readable cell.json the daemon's own log lines still count.
    const holds =
      cell.logs?.store.longWriteHoldsMs ?? (logs ? tsHolds(logs).map((h) => h.ms) : null);
    return holds ? { maxMs: Math.max(0, ...holds), over250ms: holds.length } : null;
  }
  const writers = Object.values(rustStats(cell)[0]?.writers ?? {});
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
 * The Rust legs with more edits slower than 60 s than the TS leg of the same pair, and why
 * that fails them: the longer limit lets a slow sandbox through, not a slow beta. No reason
 * where there is nothing to compare: such a pair is never a pass.
 */
export function slowerLegs(dir, meta) {
  const slower = {};
  for (const rust of meta.cells.filter((c) => c.used && c.backend === "rust")) {
    const ts = meta.cells.find(
      (c) => c.base === rust.base && c.rep === rust.rep && c.backend === "ts",
    );
    if (!ts) continue;
    const [stable, beta] = [ts, rust].map((c) => readLeg(dir, c, []).rows);
    if (sessionFacts(stable).edits !== sessionFacts(beta).edits) continue;
    const [allowed, slow] = [stable, beta].map((rows) => slowEdits(rows).length);
    if (slow > allowed)
      slower[rust.name] =
        `${slow} edits slower than ${USUAL_MS / 1000} s, more than the TS leg's ${allowed}`;
  }
  return slower;
}

/** How long each daemon of a leg lived, of those seen for 1 s or longer; null when not known. */
function daemonLives(path) {
  try {
    const { processes } = JSON.parse(readFileSync(join(path, "samples.json"), "utf8"));
    // One still there at the end of the leg has no exit.
    const lives = daemonsOf(processes).map((p) => (p.exit ?? p.last) - p.first);
    const long = lives.filter((ms) => ms >= 1000);
    return { count: long.length, minMs: Math.min(...long), maxMs: Math.max(...long) };
  } catch {
    // It says what happened and decides nothing, so a missing file is no error of the leg.
    return null;
  }
}

/** One leg's facts from its folder in the results `dir`, with the errors the gates gave it. */
export const legFacts = (dir, plan, errors) => ({
  ...facts(readLeg(dir, plan, errors)),
  daemons: daemonLives(join(dir, "cells", plan.name)),
});

function readLeg(dir, plan, errors) {
  const path = join(dir, "cells", plan.name);
  const file = join(path, "cell.json");
  const leg = { backend: plan.backend, errors: [...errors], cell: null, rows: [], logs: "" };
  // A damaged file must not hide the other files or the other leg.
  const attempt = (what, read) => {
    try {
      read();
    } catch (error) {
      leg.errors = leg.errors.filter((e) => e !== error.message);
      leg.errors.push(`${what}: ${error.message}`);
    }
  };
  if (existsSync(file))
    attempt("cell.json", () => {
      leg.cell = JSON.parse(readFileSync(file, "utf8"));
    });
  const logs = join(path, "logs");
  if (existsSync(logs))
    attempt("logs", () => {
      for (const name of readdirSync(logs)) leg.logs += readFileSync(join(logs, name), "utf8");
    });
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

function facts({ backend, errors, cell, rows, logs }) {
  const used = cell?.used ?? {};
  return {
    backend,
    errors,
    failedStep: used.steps?.find((s) => !s.ok)?.name ?? null,
    before: used.before ?? null,
    // The first runs of these cells, on 2026-12-23, sampled every 100 ms and did not record it.
    sampleMs: cell ? (cell.sampleMs ?? 100) : null,
    firstMessage: used.firstMessage ?? [],
    listed: used.listed ?? [],
    own: ownHolds(cell ?? { backend }, logs),
    longest: namedHolds(cell ?? { backend }, logs),
    failures: used.lastStats?.writers
      ? { owner: used.lastStats.ownerFailures, cleanup: used.lastStats.cleanupFailures }
      : null,
    kernel: kernelHolds(used.locks),
    slow: slowEdits(rows, used.locks?.longest),
    limits: limitsOf(rows),
    reruns: used.reruns ?? null,
    lostCoverage: cell?.final
      ? Object.fromEntries(cell.final.map((e, i) => [`wt${i}`, e.lostCoverage ?? 0]))
      : null,
    coverageUnsettled: errors.some((e) => e.includes(UNSETTLED)),
    steps: used.steps ?? [],
    sessions: sessionFacts(rows),
  };
}
