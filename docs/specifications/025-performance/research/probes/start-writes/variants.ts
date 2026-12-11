// Throwaway (start-writes probe, spec 025 row 025-60): deferredStart's clear, and cheaper writes of the same rows,
// each on a fresh copy of the filled store. Run with tsx from a checkout that instrument.py and instrument-sw.py
// patched (for the statement stats), placed at <checkout>/sw/variants.ts.
// usage: tsx sw/variants.ts <clean store.sqlite> <variant> <work dir> [--stats]
// Prints one JSON line: times (ms), row counts, and digests of the rows readers read, for comparison across variants.
import { createHash } from "node:crypto";
import { DatabaseSync } from "node:sqlite";
import { copyFileSync, mkdirSync, rmSync } from "node:fs";
import { join } from "node:path";
import { performance } from "node:perf_hooks";
import { stmtProbe } from "../src/core/start-marks.js";
import { createStateSink } from "../src/core/state/sink.js";
import { openStore } from "../src/core/store/open.js";
import { connectionOf } from "../src/core/store/store.js";
import { statesMarkerMetaKey } from "../src/core/store/write-markers.js";
import type { Store } from "../src/core/types/store.js";
import { ensureCheckId, locationParams } from "../src/core/store/codec.js";
import { originWorktree } from "../src/core/types/state.js";

const [clean, variant, work] = process.argv.slice(2) as [string, string, string];
const stats = process.argv.includes("--stats");
rmSync(work, { recursive: true, force: true });
mkdirSync(join(work, "squeal"), { recursive: true });
copyFileSync(clean, join(work, "squeal", "store.sqlite"));
const opened = openStore(work as never, { create: false });
if ("reason" in opened) throw new Error(`open: ${JSON.stringify(opened)}`);
const store = opened as Store;
const conn = connectionOf(store);
const db = conn.db;
const one = (sql: string, ...p: unknown[]) => db.prepare(sql).get(...(p as never[])) as Record<string, unknown>;
const all = (sql: string, ...p: unknown[]) => db.prepare(sql).all(...(p as never[])) as Record<string, unknown>[];

const worktrees = all("SELECT DISTINCT worktree_id FROM test_file_keys").map((r) => String(r.worktree_id));
if (worktrees.length !== 1) throw new Error(`worktrees with key rows: ${worktrees.length}`);
const wt = worktrees[0] as string;
const rows = store.testFileKeys.list(wt as never);
const revision = Math.max(...rows.map((r) => Number(r.revision))) + 1;
const markerKey = statesMarkerMetaKey(wt as never);
const triggers = all("SELECT name, sql FROM sqlite_master WHERE type = 'trigger' ORDER BY name") as { name: string; sql: string }[];
const MARKER_STATE_TRIGGERS = triggers.filter((t) => /^squeal_marker_(known_states|test_file_keys)_/.test(t.name));
const BORN = triggers.filter((t) => t.name.startsWith("squeal_born_"));
const PARTIAL = ["known_states_non_pass", "known_states_import_origin", "test_file_keys_by_key"];

const STALE = "CASE WHEN outcome = 'unknown' THEN 'unknown' ELSE 'stale' END";
const KEYED = `check_id IN (SELECT c.id FROM checks c JOIN test_file_keys k
  ON k.project = c.project AND k.path = c.test_path WHERE k.worktree_id = ?1)`;
const before = {
  states: Number(one("SELECT count(*) n FROM known_states WHERE worktree_id = ?", wt).n),
  keyed: Number(one(`SELECT count(*) n FROM known_states WHERE worktree_id = ?1 AND ${KEYED}`, wt).n),
  toChange: Number(one(`SELECT count(*) n FROM known_states WHERE worktree_id = ?1 AND ${KEYED}
    AND (validity IS NOT ${STALE} OR pending_phase IS NOT NULL)`, wt).n),
  keyRows: rows.length,
  keyRowsNonNull: rows.filter((r) => r.key !== null).length,
  marker: one("SELECT value FROM meta WHERE key = ?", markerKey)?.value ?? null,
  totalChanges: 0,
};

// Untimed setup for the cost-split variants.
const drop = (ts: { name: string }[]) => { for (const t of ts) db.exec(`DROP TRIGGER ${t.name}`); };
if (variant === "sink-nomarker" || variant === "sink-notrig") drop(MARKER_STATE_TRIGGERS);
if (variant === "sink-noborn" || variant === "sink-notrig") drop(BORN);
if (variant === "sink-noidx") for (const i of PARTIAL) db.exec(`DROP INDEX IF EXISTS ${i}`);
const changes0 = Number(one("SELECT total_changes() n").n);
// Another connection (a hook or another worktree's daemon): one warm read before the write, one after its commit.
const other = new DatabaseSync(join(work, "squeal", "store.sqlite"));
const otherRead = other.prepare("SELECT count(*) n FROM known_states WHERE worktree_id = ? AND validity = 'current'");
const timedRead = () => { const a = performance.now(); otherRead.get(wt); return +(performance.now() - a).toFixed(2); };
const readerBeforeMs = (timedRead(), timedRead());

const nullRows = rows.map((r) => ({ ...r, key: null, revision, pending: null }));
const refs = rows.map((r) => r.testFile);
const laps: Record<string, number> = {};
let inside = 0;
if (stats) stmtProbe.stats = new Map();
const t0 = performance.now();
store.transaction(() => {
  let t = performance.now();
  const lap = (name: string) => { const n = performance.now(); laps[name] = n - t; t = n; };
  if (variant === "sink-upsert") {
    const states = store.knownStates;
    const upsertMany = (list: readonly any[]) => conn.transaction(() => {
      const now = Date.now();
      for (const st of list) {
        const origin = st.origin;
        conn.run(
          `INSERT INTO known_states (worktree_id, check_id, outcome, validity,
             pending_phase, observed_at, commit_sha, origin_kind, origin_worktree,
             origin_commit, duration_ms, location_path, location_line, location_column,
             summary, fingerprint)
           VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
           ON CONFLICT (worktree_id, check_id) DO UPDATE SET outcome = excluded.outcome,
             validity = excluded.validity, pending_phase = excluded.pending_phase,
             observed_at = excluded.observed_at, commit_sha = excluded.commit_sha,
             origin_kind = excluded.origin_kind, origin_worktree = excluded.origin_worktree,
             origin_commit = excluded.origin_commit, duration_ms = excluded.duration_ms,
             location_path = excluded.location_path, location_line = excluded.location_line,
             location_column = excluded.location_column, summary = excluded.summary,
             fingerprint = excluded.fingerprint`,
          st.worktreeId, ensureCheckId(conn, st.check, now), st.outcome, st.validity, st.pendingPhase,
          st.observedAt, st.commit,
          origin === null || origin.kind === "imported" ? null : origin.kind,
          origin === null ? null : originWorktree(origin),
          origin === null || origin.kind === "own" ? null : origin.commit,
          st.durationMs, ...locationParams(st.location), st.summary, st.fingerprint,
        );
      }
    });
    const patched = new Proxy(store, { get: (o, k) => k === "knownStates" ? { ...states, upsertMany } : (o as any)[k] });
    store.testFileKeys.upsertMany(nullRows as never);
    lap("keys");
    createStateSink(patched as Store).refresh(wt as never, revision as never, { checkpointId: null }, refs);
    lap("states");
  } else if (variant.startsWith("sink")) {
    // What Ledger.#write does for deferredStart's rows: the key rows (all changed), then sink.refresh of every file.
    store.testFileKeys.upsertMany(nullRows as never);
    lap("keys");
    createStateSink(store).refresh(wt as never, revision as never, { checkpointId: null }, refs);
    lap("states");
  } else if (variant === "set" || variant === "set-marker-once") {
    const once = variant === "set-marker-once";
    if (once) drop(MARKER_STATE_TRIGGERS);
    lap("drop");
    db.prepare(`UPDATE test_file_keys SET key = NULL, revision = ?2, pending = NULL
      WHERE worktree_id = ?1 AND (key IS NOT NULL OR revision IS NOT ?2 OR pending IS NOT NULL)`).run(wt, revision);
    lap("keys");
    db.prepare(`UPDATE known_states SET validity = ${STALE}, pending_phase = NULL
      WHERE worktree_id = ?1 AND ${KEYED} AND (validity IS NOT ${STALE} OR pending_phase IS NOT NULL)`).run(wt);
    lap("states");
    if (once) {
      for (const tr of MARKER_STATE_TRIGGERS) db.exec(tr.sql);
      db.prepare(`INSERT INTO meta (key, value) VALUES (?, lower(hex(randomblob(8))))
        ON CONFLICT (key) DO UPDATE SET value = excluded.value`).run(markerKey);
    }
    lap("recreate");
  } else if (variant === "row-update") {
    const k = db.prepare(`UPDATE test_file_keys SET key = NULL, revision = ?, pending = NULL
      WHERE worktree_id = ? AND project = ? AND path = ?`);
    for (const r of rows) k.run(revision, wt, r.testFile.project, r.testFile.path);
    lap("keys");
    const ids = all(`SELECT check_id, outcome FROM known_states WHERE worktree_id = ?1 AND ${KEYED}
      AND (validity IS NOT ${STALE} OR pending_phase IS NOT NULL)`, wt);
    const s = db.prepare("UPDATE known_states SET validity = ?, pending_phase = NULL WHERE worktree_id = ? AND check_id = ?");
    for (const r of ids) s.run(r.outcome === "unknown" ? "unknown" : "stale", wt, Number(r.check_id));
    lap("states");
  } else throw new Error(`variant ${variant}`);
  inside = performance.now();
});
const t1 = performance.now();
const readerAfterMs = timedRead();
const readerSecondMs = timedRead();
other.close();
const statLines = stats ? [...(stmtProbe.stats ?? new Map())].sort((a, b) => b[1].ms - a[1].ms)
  .map(([sql, e]) => ({ n: e.n, ms: +e.ms.toFixed(1), sql })) : undefined;
stmtProbe.stats = null;
if (variant === "sink-notrig" || variant === "sink-nomarker" || variant === "sink-noborn") {
  // put the triggers back, so the digest compares the same schema
  for (const tr of [...MARKER_STATE_TRIGGERS, ...BORN]) db.exec(tr.sql.replace(/^CREATE TRIGGER /, "CREATE TRIGGER IF NOT EXISTS "));
}
const digest = (sql: string, ...p: unknown[]) => createHash("sha256").update(JSON.stringify(all(sql, ...p))).digest("hex").slice(0, 16);
const after = {
  states: digest(`SELECT worktree_id, check_id, outcome, validity, pending_phase, observed_at, commit_sha, origin_kind,
    origin_worktree, origin_commit, duration_ms, location_path, location_line, location_column, summary, fingerprint
    FROM known_states ORDER BY worktree_id, check_id`),
  keys: digest("SELECT * FROM test_file_keys ORDER BY worktree_id, project, path"),
  born: digest("SELECT * FROM state_born ORDER BY id"),
  bornSeq: one("SELECT seq FROM sqlite_sequence WHERE name = 'state_born'")?.seq ?? null,
  checks: Number(one("SELECT count(*) n FROM checks").n),
  transitions: Number(one("SELECT count(*) n FROM transitions").n),
  triggers: digest("SELECT name, sql FROM sqlite_master WHERE type = 'trigger' ORDER BY name"),
  markerMoved: (one("SELECT value FROM meta WHERE key = ?", markerKey)?.value ?? null) !== before.marker,
  validity: all("SELECT validity, count(*) n FROM known_states WHERE worktree_id = ? GROUP BY validity ORDER BY 1", wt),
  totalChanges: Number(one("SELECT total_changes() n").n) - changes0,
};
console.log(JSON.stringify({ variant, stats, totalMs: +(t1 - t0).toFixed(1), commitMs: +(t1 - inside).toFixed(1), readerBeforeMs, readerAfterMs, readerSecondMs,
  laps: Object.fromEntries(Object.entries(laps).map(([k, v]) => [k, +v.toFixed(1)])), before, after, statLines }));
store.close();
rmSync(work, { recursive: true, force: true });
