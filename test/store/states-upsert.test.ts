import { createHash } from "node:crypto";
import { describe, expect, it } from "vitest";
import { ensureCheckId, locationParams } from "../../src/core/store/codec.js";
import { SELECT_STATES, toKnownState } from "../../src/core/store/repos/states.js";
import { ensureBirthMarks } from "../../src/core/store/state-born.js";
import { connectionOf } from "../../src/core/store/store.js";
import { ensureWriteMarkers, statesMarkerMetaKey } from "../../src/core/store/write-markers.js";
import { type KnownState, originWorktree } from "../../src/core/types/state.js";
import type { Store } from "../../src/core/types/store.js";
import { fakeCommonDir, knownState, open, testCheck } from "./helpers.js";

/*
 * Row 025-62 (spec 025 D25, `research/start-writes.md` Q2 variant A): the
 * states write is `INSERT ... ON CONFLICT DO UPDATE`, not `INSERT OR
 * REPLACE`. On a table with triggers REPLACE cost 92 µs a row against
 * 19 µs. The rows, the birth marks, the trigger set and whether the states
 * marker moves must end as they did; only the rowid of an updated row stays.
 */

const WT = "wt-upsert";
const OTHER = "wt-quiet";

/** The `INSERT OR REPLACE` the states repository wrote before this row, as earlier releases still write. */
function replaceMany(store: Store, states: readonly KnownState[]): void {
  const conn = connectionOf(store);
  conn.transaction(() => {
    const now = Date.now();
    for (const s of states) {
      const origin = s.origin;
      conn.run(
        `INSERT OR REPLACE INTO known_states (worktree_id, check_id, outcome, validity,
           pending_phase, observed_at, commit_sha, origin_kind, origin_worktree,
           origin_commit, duration_ms, location_path, location_line, location_column,
           summary, fingerprint)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)`,
        s.worktreeId,
        ensureCheckId(conn, s.check, now),
        s.outcome,
        s.validity,
        s.pendingPhase,
        s.observedAt,
        s.commit,
        origin === null || origin.kind === "imported" ? null : origin.kind,
        origin === null ? null : originWorktree(origin),
        origin === null || origin.kind === "own" ? null : origin.commit,
        s.durationMs,
        ...locationParams(s.location),
        s.summary,
        s.fingerprint,
      );
    }
  });
}

const base = (worktreeId: string, name: string): KnownState =>
  knownState(worktreeId, testCheck(name));

/** The rows the store holds before the write: three in `WT`, one in `OTHER`. */
const SEED: readonly KnownState[] = [
  base(WT, "changes"),
  { ...base(WT, "empties"), location: { path: "src/a.ts", line: 3, column: 9 }, commit: "c1" },
  base(WT, "same"),
  base(OTHER, "changes"),
];

/** The write: every column of one row changed, a row whose every nullable column goes to null, one unchanged, one new. */
const WRITE: readonly KnownState[] = [
  {
    worktreeId: WT,
    check: testCheck("changes"),
    outcome: "pass",
    validity: "pending",
    pendingPhase: "running",
    observedAt: 99,
    commit: "c2",
    origin: { kind: "imported", importId: "imp-1", commit: "c3" },
    durationMs: 12.5,
    location: { path: "src/b.ts", line: 4, column: 1 },
    summary: "other",
    fingerprint: "Error: other",
  },
  {
    worktreeId: WT,
    check: testCheck("empties"),
    outcome: "unknown",
    validity: "unknown",
    pendingPhase: null,
    observedAt: null,
    commit: null,
    origin: null,
    durationMs: null,
    location: null,
    summary: null,
    fingerprint: null,
  },
  base(WT, "same"),
  { ...base(WT, "born"), origin: { kind: "own" }, outcome: "skip", validity: "stale" },
];

function seeded(): Store {
  const store = open(fakeCommonDir());
  for (const id of [WT, OTHER]) {
    store.worktrees.upsert({
      id,
      root: `/tmp/${id}`,
      commonDir: "/tmp/.git",
      isMain: id === WT,
      registeredAt: 1,
      daemon: null,
    });
  }
  ensureWriteMarkers(store);
  ensureBirthMarks(store);
  replaceMany(store, SEED);
  return store;
}

const hash = (rows: unknown) => createHash("sha256").update(JSON.stringify(rows)).digest("hex");

const markers = (store: Store) => [WT, OTHER].map((id) => store.meta.get(statesMarkerMetaKey(id)));

/** As the research's `variants.ts` digests: every column, the birth marks, the triggers, which markers moved. */
function digest(store: Store, before: readonly (string | null)[]) {
  const conn = connectionOf(store);
  const after = markers(store);
  return {
    states: hash(conn.all("SELECT * FROM known_states ORDER BY worktree_id, check_id")),
    born: hash(conn.all("SELECT * FROM state_born ORDER BY id")),
    sequence: hash(conn.all("SELECT * FROM sqlite_sequence ORDER BY name")),
    triggers: hash(
      conn.all(
        "SELECT name, tbl_name, sql FROM sqlite_master WHERE type = 'trigger' ORDER BY name",
      ),
    ),
    moved: before.map((value, i) => value !== after[i]),
  };
}

const rowids = (store: Store) =>
  connectionOf(store)
    .all(
      "SELECT rowid AS id, check_id FROM known_states WHERE worktree_id = ? ORDER BY check_id",
      WT,
    )
    .map((row) => [Number(row.check_id), Number(row.id)]);

describe("the states write is an upsert (row 025-62)", () => {
  it("leaves the rows, birth marks, triggers and marker moves that INSERT OR REPLACE left", () => {
    const today = seeded();
    const upsert = seeded();
    const beforeToday = markers(today);
    const beforeUpsert = markers(upsert);
    replaceMany(today, WRITE);
    upsert.knownStates.upsertMany(WRITE);
    const expected = digest(today, beforeToday);
    expect(digest(upsert, beforeUpsert)).toEqual(expected);
    expect(expected.moved).toEqual([true, false]);
  });

  it("reads back every written column, as any release reads the table", () => {
    const store = seeded();
    store.knownStates.upsertMany(WRITE);
    const read = connectionOf(store)
      .all(`${SELECT_STATES} WHERE s.worktree_id = ?`, WT)
      .map(toKnownState);
    const byName = (states: readonly KnownState[]) =>
      [...states].sort((a, b) =>
        a.check.kind === "test" && b.check.kind === "test"
          ? a.check.fullName.localeCompare(b.check.fullName)
          : 0,
      );
    expect(byName(read)).toEqual(byName(WRITE));
    expect(store.knownStates.list(OTHER)).toEqual([base(OTHER, "changes")]);
  });

  it("updates a row in place, where REPLACE gave it a new rowid", () => {
    const store = seeded();
    const before = rowids(store);
    store.knownStates.upsertMany(WRITE.slice(0, 3));
    expect(rowids(store)).toEqual(before);
  });

  it("keeps a birth mark that an earlier release's REPLACE then rewrites", () => {
    const store = seeded();
    store.knownStates.upsertMany(WRITE);
    const born = () => connectionOf(store).all("SELECT * FROM state_born ORDER BY id");
    const marks = born();
    replaceMany(store, SEED);
    store.knownStates.upsertMany(WRITE);
    expect(born()).toEqual(marks);
  });
});
