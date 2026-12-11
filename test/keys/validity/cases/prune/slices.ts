import type { Case } from "../../case.js";

/*
 * Row 021-09 (spec 021 D3): the prune runs as slices of one write
 * transaction each. Whether it runs at once (`Store.prune`) or slice by
 * slice, it keeps and removes what the last release's single pass did:
 * results under a live key or newest on main, a removed worktree's rows and
 * runs, expired checkpoints and checks no row names, then the size cap.
 */
export const PRUNE_SLICES: readonly Case[] = [
  {
    kind: "prune",
    name: "a removed worktree, expired results, runs and checkpoints, at 7 days",
    why: "021-09: a prune in slices keeps and removes what the single pass did, logs included",
    input: {
      worktrees: [
        { id: "main", root: "main", rows: 2 },
        { id: "linked", root: "live", rows: 2 },
        { id: "removed", root: "gone", rows: 3 },
      ],
      liveKeys: [{ worktree: "linked", key: "k-live" }],
      results: [
        { worktree: "removed", key: "k-removed-old", count: 300, daysAgo: 30, run: "r-removed" },
        { worktree: "removed", key: "k-removed-new", count: 2, daysAgo: 3, run: "r-removed-kept" },
        { worktree: "linked", key: "k-live", count: 2, daysAgo: 30, run: "r-live" },
        { worktree: "linked", key: "k-old", count: 300, daysAgo: 20, run: "r-old" },
        { worktree: "main", key: "k-main", count: 2, daysAgo: 30, run: "r-main" },
      ],
      runs: [
        { id: "r-removed", worktree: "removed", endedDaysAgo: 30, checkpoint: "cp-removed" },
        { id: "r-removed-kept", worktree: "removed", endedDaysAgo: 3 },
        { id: "r-live", worktree: "linked", endedDaysAgo: 30 },
        { id: "r-old", worktree: "linked", endedDaysAgo: 20, checkpoint: "cp-old" },
        { id: "r-main", worktree: "main", endedDaysAgo: 30 },
        { id: "r-running", worktree: "linked", endedDaysAgo: null },
        { id: "r-recent", worktree: "linked", endedDaysAgo: 1 },
      ],
      checkpoints: [
        { id: "cp-removed", worktree: "removed", completedDaysAgo: 30 },
        { id: "cp-old", worktree: "linked", completedDaysAgo: 20 },
        { id: "cp-new", worktree: "linked", completedDaysAgo: 1 },
      ],
    },
  },
  {
    kind: "prune",
    name: "loaded lists beside expired and kept results, at 7 days (row 022-03)",
    why: "022 D3 (amended, row 022-05): every stored list goes, and changes nothing the prune keeps or removes",
    input: {
      worktrees: [{ id: "linked", root: "live", rows: 1 }],
      liveKeys: [{ worktree: "linked", key: "k-live" }],
      results: [
        { worktree: "linked", key: "k-live", count: 2, daysAgo: 30, run: "r-live" },
        { worktree: "linked", key: "k-old", count: 2, daysAgo: 20, run: "r-old" },
        { worktree: "linked", key: "k-new", count: 2, daysAgo: 1, run: "r-new" },
      ],
      loadedLists: ["k-live", "k-new", "k-old", "k-none"],
    },
  },
  {
    kind: "prune",
    name: "a removed worktree's recorded listings go with it, a live one's stay (row 025-58)",
    why: "025-58: worktree_listing_views rows are per worktree; no key reads them",
    input: {
      worktrees: [
        { id: "linked", root: "live", rows: 1 },
        { id: "removed", root: "gone", rows: 1 },
      ],
      results: [],
      listingViews: ["linked", "removed"],
    },
  },
  {
    kind: "prune",
    name: "the size cap evicts the unprotected results, then main's, never a live key's",
    why: "021-09: the cap's eviction in slices removes what the single pass did, tier by tier",
    input: {
      worktrees: [
        { id: "main", root: "main" },
        { id: "linked", root: "live", rows: 1 },
      ],
      liveKeys: [{ worktree: "linked", key: "k-live" }],
      results: [
        { worktree: "linked", key: "k-recent", count: 200, daysAgo: 1, run: "r-linked" },
        { worktree: "main", key: "k-main", count: 50, daysAgo: 1, run: "r-main" },
        { worktree: "linked", key: "k-live", count: 5, daysAgo: 1, run: "r-linked" },
      ],
      maxSizeMb: 0,
    },
  },
  {
    kind: "prune",
    name: "an expired replaced failure and a fallen unknown run, beside kept ones (row 025-10)",
    why: "025-10: each expiry step reads first and writes only when one is due; what it drops and keeps is the single pass's",
    input: {
      worktrees: [{ id: "linked", root: "live", rows: 1 }],
      results: [{ worktree: "linked", key: "k-new", count: 1, daysAgo: 1, run: "r-new" }],
      runs: [
        { id: "r-expired", worktree: "linked", endedDaysAgo: 20 },
        { id: "r-kept", worktree: "linked", endedDaysAgo: 20 },
        { id: "r-unknown", worktree: "linked", endedDaysAgo: 20 },
      ],
      meta: {
        "replaced-failures": [replaced("r-expired", 20), replaced("r-kept", 1)],
        "unknown-runs": [
          {
            worktreeId: "linked",
            testFile: { project: "", path: "test/gone.test.ts" },
            runId: "r-unknown",
            revision: 1,
            reason: "not run: the run failed to start",
            at: 0,
          },
        ],
      },
    },
  },
  {
    kind: "prune",
    name: "expired import groups and dead-worktree re-keys, beside kept imports (row 018-85)",
    why: "018-85: import-table pruning removes only expired unreferenced import metadata and changes no core prune output",
    input: {
      worktrees: [{ id: "linked", root: "live", rows: 1 }],
      results: [{ worktree: "import:imp-res", key: "k-imp", count: 1, daysAgo: 1, run: "r-imp" }],
      imports: "all",
    },
  },
  {
    kind: "prune",
    name: "expired base import tables without identities or re-keys (row 018-85)",
    why: "018-85: base-only import tables prune cleanly and change no core prune output",
    input: {
      worktrees: [{ id: "linked", root: "live", rows: 1 }],
      results: [],
      imports: "base",
    },
  },
];

/** A replaced failure of run `runId`, recorded `daysAgo` before the case's now (400 days). */
function replaced(runId: string, daysAgo: number) {
  const recordedAt = (400 - daysAgo) * 24 * 60 * 60 * 1000;
  return {
    check: { kind: "test", project: "", testPath: `test/${runId}.test.ts`, fullName: "t" },
    key: `k-${runId}`,
    provenance: { runId, worktreeId: "linked", revision: 1, recordedAt },
    durationMs: 1,
    failureId: null,
    loadPerCpu: null,
    replacedBy: { runId: "later", worktreeId: "linked", recordedAt },
  };
}
