/*
 * Row 032-21: the built inputs of `test/contracts/status-detail/`: a base
 * status snapshot with the fields the detail and configuration lines read,
 * and the parts the cases vary. Plain JSON, as `status --json` holds it.
 */

/** The cases' clock: 2026-10-25 12:00:00 UTC. */
export const NOW = Date.UTC(2026, 9, 25, 12, 0, 0);

export const ALIVE = { state: "alive", lastHeartbeatAt: NOW - 4_000 } as const;

export const DOWN = { state: "down", since: NOW - 3_600_000 } as const;

export const COUNTS = { current: 10, pending: 0, stale: 0, unknown: 0 } as const;

/** A snapshot whose every optional part is absent: the base of each case. */
export const BASE: Record<string, unknown> = {
  schemaVersion: 1,
  available: true,
  worktreeId: "wt-1",
  worktreeRoot: "/work/app",
  revision: 7,
  head: "1bc146f0aa77",
  dirty: false,
  dirtyObservedAt: 7,
  counts: COUNTS,
  testFilesWithoutChecks: { pending: 0, unknown: 0 },
  fullSuite: { atCurrentRevision: false, lastCompletedRevision: null },
  daemon: ALIVE,
  knownFailures: [],
  inherited: { count: 0, sources: [] },
  breakdown: {
    currentByOutcome: { pass: 10, fail: 0, skip: 0, unknown: 0 },
    pendingByPhase: { running: 0, queued: 0 },
    testFiles: 4,
    testFilesWithoutChecks: 0,
  },
  closureMethod: "static imports plus declared inputs",
  storeSchemaVersion: 42,
  notes: [],
  daemonNotes: [],
};

/** `BASE` with `parts` over it. */
export const snap = (parts: Record<string, unknown>): Record<string, unknown> => ({
  ...BASE,
  ...parts,
});

export const NOT_CURRENT_NONE = {
  sameKeyKept: 0,
  sameKeyNotAdopted: 0,
  environment: 0,
  closure: 0,
  observed: 0,
  content: 0,
  keysPending: 0,
  noKey: 0,
} as const;

/** An import with every file current. */
export const IMPORT = {
  importId: "imp-1",
  source: "ci (main at 9f8e7d6)",
  commit: "9f8e7d6c5b4a",
  importedAt: NOW - 60_000,
  currentResults: 40,
  testFiles: 12,
  currentFiles: 12,
  notCurrent: NOT_CURRENT_NONE,
  environmentDifferences: [],
} as const;

export const CODE = {
  v: 1,
  threshold: 20,
  over: 62,
  sinceRegistration: 2,
  since: "session",
  pending: 0,
  files: 600,
  unknown: 0,
} as const;

export const COVERAGE = {
  v: 1,
  threshold: 30,
  crap: 12,
  uncovered: 300,
  files: 500,
  waitingForRuns: 0,
  waitingForRecords: 0,
  unknown: {},
} as const;

export const LINT = {
  v: 1,
  files: 600,
  failing: 12,
  sinceRegistration: 2,
  since: "session",
  pending: 0,
  stale: 0,
  unknown: 0,
  reasons: [],
} as const;
