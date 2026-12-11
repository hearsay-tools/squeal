import { testFileId } from "../../../src/core/keys/reverse-index.js";
import { type MergeHoldRow, mergeHoldMetaKey } from "../../../src/core/scheduler/hold-rows.js";
import { publishPromotions } from "../../../src/core/scheduler/promotions-row.js";
import { unknownFilesMetaKey } from "../../../src/core/scheduler/unknown-files.js";
import { yieldsMetaKey } from "../../../src/core/scheduler/yields.js";
import { writeRemoteSummary } from "../../../src/core/status/remote-status.js";
import type { DaemonLiveness } from "../../../src/core/types/status.js";
import type { Store } from "../../../src/core/types/store.js";
import type { Built, Case } from "./cases.js";
import {
  check,
  FAST,
  keys,
  LIVE_DAEMON,
  NOW,
  type Scratch,
  SLOW_A,
  SLOW_B,
  SLOW_POLICY,
  seed,
  state,
} from "./fixture.js";

/*
 * Row 032-13: the `outstanding` cases (`outstandingOf`). Each holds a few
 * standings: a stopping daemon, the files not listed yet, the revision's
 * runner part with and without queued files, a hold, a stack bound to no
 * pool, each cause of an `unknown` file, another worktree's claim, a stale
 * file, a retry and what it waits for; `outstanding-run-cases.ts` holds the
 * running and queued files.
 */

/** The view `statusView` gives a live daemon whose heartbeat is a second old. */
export const LIVE: DaemonLiveness = { state: "alive", lastHeartbeatAt: LIVE_DAEMON.heartbeatAt };

/** Opens run `id` of `paths` in `worktreeId`, at revision 2. */
export function openRun(
  store: Store,
  worktreeId: string,
  id: string,
  paths: readonly string[],
  startedAt: number,
): void {
  store.runs.start({
    id,
    worktreeId,
    revision: 2,
    testFiles: paths.map((path) => ({ project: "", path })),
    checkpointId: null,
    logDir: `/fixture/logs/${id}`,
    startedAt,
  });
}

/** `testFileId` of a path in the default project. */
export const idOf = (path: string) => testFileId({ project: "", path });

function stopping(scratch: Scratch): Built {
  const { repo, store } = seed(scratch);
  keys(store, repo.mainId, { [FAST]: "queued" });
  const daemon: DaemonLiveness = {
    ...LIVE,
    stopping: { from: "0.0.0", since: NOW - 2_000, overdue: false },
  };
  return { repo, store, daemon };
}

function listing(scratch: Scratch): Built {
  const repo = scratch.repo();
  const store = scratch.store(repo);
  store.worktrees.upsert({
    id: repo.mainId,
    root: repo.main,
    commonDir: repo.commonDir,
    isMain: true,
    registeredAt: 1,
    daemon: LIVE_DAEMON,
  });
  store.revisions.append({
    worktreeId: repo.mainId,
    createdAt: 1,
    head: null,
    dirty: true,
    trigger: "watch",
    changes: [{ path: "src/a.ts", oldHash: null, newHash: "h1" }],
  });
  return { repo, store, daemon: LIVE };
}

/**
 * The runner part of revision 2 is pending: a queued file waits for it, one
 * promoted while the run it waits for yields reads apart, and a file keyed
 * at revision 2 with no result waits for the listing too.
 */
function unlistedQueued(scratch: Scratch): Built {
  const { repo, store } = seed(scratch);
  store.meta.set(`refined.${repo.mainId}`, "1");
  keys(store, repo.mainId, {
    [FAST]: "queued",
    "src/b.test.ts": "running",
    "src/c.test.ts": "running",
    "src/q.test.ts": "queued",
  });
  store.testFileKeys.upsertMany([
    {
      worktreeId: repo.mainId,
      testFile: { project: "", path: "src/new.test.ts" },
      key: "key-src/new.test.ts",
      revision: 2,
      pending: null,
    },
  ]);
  openRun(store, repo.mainId, "run-b", ["src/b.test.ts", "src/c.test.ts"], NOW - 25_000);
  store.meta.set(
    yieldsMetaKey(repo.mainId),
    JSON.stringify({
      at: NOW - 1_000,
      tiers: { "run-b": { kind: "yields" } },
      ended: { "run-b": 1 },
      last: {
        at: NOW - 40_000,
        runId: "run-old",
        to: "edit",
        rule: "remainder",
        remainderMs: 45_000,
        lane: "fast",
        files: [{ project: "", path: FAST }],
        runStartedAt: NOW - 50_000,
        runEndedAt: null,
      },
    }),
  );
  publishPromotions(store, repo.mainId, [{ files: [idOf(FAST)], until: NOW + 60_000 }], NOW - 500);
  return { repo, store, daemon: LIVE };
}

/**
 * The runner part is pending with no queued file, so the revision's own line
 * says it; a stale file and one never run, under `lookup-then-run-missing`.
 */
function unlistedLine(scratch: Scratch): Built {
  const { repo, store } = seed(scratch, {
    ...SLOW_POLICY,
    baseline: { onStart: "lookup-then-run-missing" },
  });
  store.meta.set(`refined.${repo.mainId}`, "1");
  keys(store, repo.mainId, { "src/n.test.ts": null, "src/s.test.ts": null });
  store.knownStates.upsertMany([
    state(repo.mainId, check(FAST, "fails"), { validity: "stale", outcome: "fail" }),
    state(repo.mainId, check(FAST, "passes"), { validity: "stale" }),
    state(repo.mainId, check("src/s.test.ts", "skipped"), { validity: "stale", outcome: "skip" }),
    state(repo.mainId, check(SLOW_A, "a"), { validity: "stale" }),
    state(repo.mainId, check(SLOW_B, "b")),
  ]);
  return { repo, store, daemon: LIVE };
}

/** A merge holds the queued files; one never run is not held. */
function onHold(scratch: Scratch): Built {
  const { repo, store } = seed(scratch);
  const merge: MergeHoldRow = {
    v: 1,
    since: NOW - 30_000,
    revision: 2,
    paths: ["src/x.ts"],
    count: 1,
  };
  store.meta.set(mergeHoldMetaKey(repo.mainId), JSON.stringify(merge));
  keys(store, repo.mainId, { [FAST]: "queued", "src/b.test.ts": "queued", [SLOW_A]: "queued" });
  return { repo, store, daemon: LIVE };
}

/** A stack bound to no pool runs no queued file; a dormant remote is why a file never ran. */
function remoteUnbound(scratch: Scratch): Built {
  const { repo, store } = seed(scratch);
  writeRemoteSummary(
    store,
    repo.mainId,
    "box dormant: no pool free (local 2/2, lan-1 (unreachable)); not run until the next code edit or squeal run",
  );
  keys(store, repo.mainId, { [FAST]: "queued", "src/n.test.ts": null });
  return { repo, store, daemon: LIVE };
}

/** One recorded `unknown-files` entry. */
function entry(path: string, fields: Record<string, unknown>): Record<string, unknown> {
  return {
    testFile: { project: "", path },
    key: `key-${path}`,
    reason: "timed out after 600 s",
    ran: false,
    samples: [],
    revision: 2,
    at: NOW - 5_000,
    ...fields,
  };
}

/** Each cause of an `unknown` file, recorded or derived. */
function unknownCauses(scratch: Scratch): Built {
  const { repo, store } = seed(scratch);
  const paths = ["t", "r", "l", "i", "x", "k", "s", "z"].map((n) => `src/${n}.test.ts`);
  keys(store, repo.mainId, Object.fromEntries(paths.map((p) => [p, null])));
  store.testFileKeys.upsertMany([
    {
      worktreeId: repo.mainId,
      testFile: { project: "", path: "src/nokey.test.ts" },
      key: null,
      revision: 2,
      pending: null,
    },
    {
      worktreeId: repo.mainId,
      testFile: { project: "app", path: "app/a.test.ts" },
      key: "key-app/a.test.ts",
      revision: 2,
      pending: null,
    },
  ]);
  store.meta.set(
    unknownFilesMetaKey(repo.mainId),
    JSON.stringify([
      entry("src/t.test.ts", { cause: "timeout" }),
      entry("src/r.test.ts", {
        reason: "remote box unreachable: pool p full 2/2; not run here",
        cause: "runner",
        notRun: { whenFull: "local", pool: "p", kind: "pool-full", remote: "box", counts: "2/2" },
      }),
      entry("src/l.test.ts", {
        reason: 'remote box unreachable; not run here (whenLost "not-run")',
        cause: "runner",
      }),
      entry("src/i.test.ts", { reason: "npm ci failed", cause: "install", notRun: null }),
      entry("src/x.test.ts", { reason: "inputs moved", ran: true, cause: "later", samples: ["a"] }),
      entry("src/k.test.ts", { key: "old-key", cause: "timeout" }),
      { testFile: { project: "", path: "src/z.test.ts" }, key: "key-src/z.test.ts" },
    ]),
  );
  store.knownStates.upsertMany([
    state(repo.mainId, check("src/s.test.ts", "crashed"), {
      validity: "unknown",
      outcome: "unknown",
      summary: "worker exited",
    }),
    state(repo.mainId, check("src/z.test.ts", "kept none"), {
      validity: "unknown",
      outcome: "unknown",
    }),
    state(
      repo.mainId,
      { kind: "setup", project: "app", testPath: "app/setup.ts" },
      {
        outcome: "fail",
        summary: "setup threw",
      },
    ),
    state(repo.mainId, check(SLOW_A, "a")),
    state(repo.mainId, check(SLOW_B, "b")),
  ]);
  return { repo, store, daemon: LIVE, load: { oneMinute: 9.25, cpus: 8 } };
}

/**
 * Another worktree's live daemon runs keys of this worktree's files: a
 * stale, a queued and an unknown one wait for it, a queued one with a result
 * stored at its key does not; under a run timeout of 120 s.
 */
function claims(scratch: Scratch): Built {
  const policy = { ...SLOW_POLICY, runner: { timeoutMs: 120_000 } };
  const { repo, store } = seed(scratch, policy);
  const feature = repo.addWorktree("feature");
  store.worktrees.upsert({
    id: feature.id,
    root: feature.root,
    commonDir: repo.commonDir,
    isMain: false,
    registeredAt: 2,
    daemon: LIVE_DAEMON,
  });
  const claimed = [FAST, "src/b.test.ts", "src/c.test.ts", "src/d.test.ts"];
  keys(store, feature.id, Object.fromEntries(claimed.map((p) => [p, "running"])));
  keys(store, repo.mainId, {
    "src/b.test.ts": "queued",
    "src/c.test.ts": "queued",
    "src/d.test.ts": null,
  });
  store.knownStates.upsertMany([
    state(repo.mainId, check(FAST, "passes"), { validity: "stale" }),
    state(repo.mainId, check(SLOW_A, "a")),
    state(repo.mainId, check(SLOW_B, "b")),
  ]);
  store.results.putMany([
    {
      check: check("src/c.test.ts", "c works"),
      key: "key-src/c.test.ts",
      outcome: "pass",
      durationMs: 3,
      location: null,
      fingerprint: null,
      summary: null,
      errors: [],
      provenance: {
        worktreeId: feature.id,
        revision: 1,
        commit: null,
        dirty: true,
        runId: "run-c",
        recordedAt: NOW - 5_000,
      },
    },
  ]);
  return {
    repo,
    store,
    daemon: LIVE,
    others: [{ name: "feature", root: feature.root, id: feature.id, fixedId: "2222222222222222" }],
  };
}

export const OUTSTANDING_CASES: readonly Case[] = [
  { name: "outstanding-stopping", build: stopping },
  { name: "outstanding-listing", build: listing },
  { name: "outstanding-unlisted-queued", build: unlistedQueued },
  { name: "outstanding-unlisted-line", build: unlistedLine },
  { name: "outstanding-on-hold", build: onHold },
  { name: "outstanding-remote-unbound", build: remoteUnbound },
  { name: "outstanding-unknown-causes", build: unknownCauses },
  { name: "outstanding-claims", build: claims },
];
