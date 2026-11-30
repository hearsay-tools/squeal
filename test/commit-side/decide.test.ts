import { describe, expect, it } from "vitest";
import type { SideFile } from "../../src/cli/proof-side.js";
import { type ProofWordsContext, proofWords } from "../../src/cli/proof-side-words.js";
import type { SideState } from "../../src/cli/status-at-report.js";
import { statusWords } from "../../src/cli/status-at-side-words.js";
import {
  type CommitSideState,
  decide,
  type FileFacts,
  type SideFacts,
} from "../../src/core/commit-side/side.js";
import type {
  AbsolutePath,
  EpochMs,
  RelativePath,
  RevisionNumber,
  WorktreeId,
} from "../../src/core/types/common.js";
import type { CheckKey } from "../../src/core/types/keys.js";
import type { ResultRecord } from "../../src/core/types/store-records.js";

const COMMIT = "0123456789abcdef0123456789abcdef01234567";
const AT = COMMIT.slice(0, 9);
const OWN = "wt-own" as WorktreeId;
const OTHER = "wt-other" as WorktreeId;
const COMMIT_WT = "wt-commit" as WorktreeId;
const PATH = "test/a.test.ts" as RelativePath;
const KEY = "key-aaaa1111" as CheckKey;
const TREE_ROOT = "/tmp/commit-wt" as AbsolutePath;

interface Row {
  readonly name: string;
  readonly side: SideFacts;
  readonly file: FileFacts;
  readonly state: CommitSideState;
  readonly status: SideState;
  readonly proof: SideFile;
  readonly proofContext?: Partial<ProofWordsContext>;
}

const unknownProof = (reason: string): SideFile => ({
  end: { end: "unknown", reason },
  from: null,
  stored: false,
  notStored: null,
  runs: 0,
});

function makeRecord(opts: {
  readonly outcome: "pass" | "fail";
  readonly worktreeId: WorktreeId;
  readonly recordedAt: number;
  readonly fullName?: string;
}): ResultRecord {
  const fullName = opts.fullName ?? "adds numbers";
  return {
    check: { kind: "test", project: "", testPath: PATH, fullName },
    key: KEY,
    outcome: opts.outcome,
    durationMs: 10,
    location: null,
    fingerprint: null,
    summary: opts.outcome === "fail" ? "expected 1 to be 2" : null,
    errors:
      opts.outcome === "fail"
        ? [
            {
              name: "AssertionError",
              message: "expected 1 to be 2",
              stack: null,
              location: null,
              diff: null,
            },
          ]
        : [],
    provenance: {
      worktreeId: opts.worktreeId,
      revision: 1 as RevisionNumber,
      commit: COMMIT,
      dirty: false,
      runId: "run-1",
      recordedAt: opts.recordedAt as EpochMs,
    },
  };
}

const PASS_COMMIT = makeRecord({ outcome: "pass", worktreeId: COMMIT_WT, recordedAt: 200 });
const PASS_OWN = makeRecord({ outcome: "pass", worktreeId: OWN, recordedAt: 300 });
const PASS_OTHER = makeRecord({ outcome: "pass", worktreeId: OTHER, recordedAt: 150 });
const FAIL_OWN = makeRecord({ outcome: "fail", worktreeId: OWN, recordedAt: 250 });

const rows: readonly Row[] = [
  // --- Rule 1: Setup ---
  {
    // W4: status-at-commit-rows.ts:186; proof-green.ts:264
    name: "W4: daemon setup failed",
    side: {
      source: "daemon",
      commit: COMMIT,
      setup: { phase: "failed", text: "pnpm install exited 1" },
    },
    file: {},
    state: { state: "not run", why: { kind: "setup", text: "pnpm install exited 1" } },
    status: { state: "not run", reason: "setup", setup: "pnpm install exited 1" },
    proof: unknownProof(`the commit daemon's setup at ${AT} failed: pnpm install exited 1`),
  },
  {
    // W5: status-at-commit-rows.ts:127; proof-green.ts:265
    name: "W5: daemon tree changed",
    side: {
      source: "daemon",
      commit: COMMIT,
      setup: { phase: "changed", changed: { path: "package-lock.json", by: "install" } },
    },
    file: {},
    state: {
      state: "not comparable",
      why: {
        kind: "changed",
        changed: { path: "package-lock.json", by: "install" },
        condition: false,
      },
    },
    status: {
      state: "not comparable",
      reason: "install changed the checkout: package-lock.json",
    },
    proof: unknownProof("install changed the checkout: package-lock.json"),
  },
  {
    // W6: status-at-commit-rows.ts:187; proof-green.ts:251,266
    name: "W6: daemon still setting up",
    side: {
      source: "daemon",
      commit: COMMIT,
      setup: { phase: "installing" },
    },
    file: {},
    state: { state: "pending", key: "", phase: "setting up" },
    status: { state: "no result", key: "", pending: "setting up" },
    proof: unknownProof("not run (budget)"),
  },
  {
    // W7 (none): status-at-commit-rows.ts:184
    name: "W7: no commit daemon serves commit",
    side: {
      source: "daemon",
      commit: COMMIT,
      setup: { phase: "unreached", why: { kind: "none" } },
    },
    file: {},
    state: { state: "not determined", why: { kind: "unreached", why: { kind: "none" } } },
    status: { state: "not determined", reason: `no commit daemon serves ${AT}` },
    proof: unknownProof(`no commit daemon serves ${AT}`),
  },
  {
    // W7 (problem, not late): status-at-commit-rows.ts:184; proof-green.ts:255
    name: "W7: commit daemon problem before budget",
    side: {
      source: "daemon",
      commit: COMMIT,
      setup: { phase: "unreached", why: { kind: "problem", text: "max commit daemons reached" } },
    },
    file: {},
    state: {
      state: "not determined",
      why: { kind: "unreached", why: { kind: "problem", text: "max commit daemons reached" } },
    },
    status: { state: "not determined", reason: "max commit daemons reached" },
    proof: unknownProof("max commit daemons reached"),
  },
  {
    // W7 (problem, late): status-at-commit-rows.ts:184; proof-green.ts:254-255
    name: "W7: commit daemon problem when late",
    side: {
      source: "daemon",
      commit: COMMIT,
      setup: {
        phase: "unreached",
        why: { kind: "problem", text: "did not answer in 60 s", late: true },
      },
    },
    file: {},
    state: {
      state: "not determined",
      why: {
        kind: "unreached",
        why: { kind: "problem", text: "did not answer in 60 s", late: true },
      },
    },
    status: { state: "not determined", reason: "did not answer in 60 s" },
    proof: unknownProof("not run (budget)"),
  },
  {
    // W7 (read failed): status-at-commit-rows.ts:184; proof-green.ts:260
    name: "W7: commit daemon read failed",
    side: {
      source: "daemon",
      commit: COMMIT,
      setup: { phase: "unreached", why: { kind: "read failed", detail: "socket closed" } },
    },
    file: {},
    state: {
      state: "not determined",
      why: { kind: "unreached", why: { kind: "read failed", detail: "socket closed" } },
    },
    status: { state: "not determined", reason: "socket closed" },
    proof: unknownProof(`its commit daemon at ${AT}: socket closed`),
  },
  {
    // W7 (tree read failed): proof-green.ts:291
    name: "W7: commit tree read failed",
    side: {
      source: "daemon",
      commit: COMMIT,
      setup: { phase: "unreached", why: { kind: "tree read failed", detail: "git failed" } },
    },
    file: {},
    state: {
      state: "not determined",
      why: { kind: "unreached", why: { kind: "tree read failed", detail: "git failed" } },
    },
    status: { state: "not determined", reason: `the commit's tree at ${AT}: git failed` },
    proof: unknownProof(`the commit's tree at ${AT}: git failed`),
  },
  {
    // W7 (budget): proof-green.ts:251,285,290
    name: "W7: daemon unreached due to budget",
    side: {
      source: "daemon",
      commit: COMMIT,
      setup: { phase: "unreached", why: { kind: "budget" } },
    },
    file: {},
    state: { state: "not determined", why: { kind: "unreached", why: { kind: "budget" } } },
    status: { state: "not determined", reason: `no commit daemon serves ${AT}` },
    proof: unknownProof("not run (budget)"),
  },

  // --- Rule 2: Listing (rule 5) ---
  {
    // W9 (unlisted, absent from tree): status-at-commit.ts:107; status-at-commit-rows.ts:188; proof-side.ts:204 (at-keys-checkout.ts:177)
    name: "W9: version lacks the file (unlisted)",
    side: { source: "checkout", commit: COMMIT },
    file: { inCommit: false, listing: { kind: "unlisted" } },
    state: { state: "absent" },
    status: { state: "absent" },
    proof: unknownProof(`test/a.test.ts does not exist at ${AT}`),
  },
  {
    // W9 (keyer absent, worktree): status-at-report.ts:144; proof-side.ts:204 (at-keys-checkout.ts:178)
    name: "W9: version lacks the file (keyer absent, worktree)",
    side: { source: "checkout", commit: COMMIT },
    file: {
      listing: {
        kind: "keyer",
        reason: "absent",
        detail: "test/a.test.ts does not exist in this worktree",
      },
    },
    state: { state: "absent" },
    status: { state: "absent" },
    proof: unknownProof("test/a.test.ts does not exist in this worktree"),
    proofContext: { where: null },
  },
  {
    // W8 (checkout failed): status-at-commit.ts:94,108; proof-side.ts:204,209
    name: "W8: checkout failed",
    side: {
      source: "checkout",
      commit: COMMIT,
      checkoutFailed: { reason: "install", detail: "pnpm install exited 1" },
    },
    file: { inCommit: true, listing: { kind: "unlisted" } },
    state: {
      state: "not determined",
      why: { kind: "checkout failed", reason: "install", detail: "pnpm install exited 1" },
    },
    status: { state: "not determined", reason: "install: pnpm install exited 1" },
    proof: unknownProof("pnpm install exited 1"),
  },
  {
    // W8 (keyer failed): status-at-report.ts:147; proof-side.ts:204,209
    name: "W8: keyer not determined",
    side: { source: "checkout", commit: COMMIT },
    file: {
      listing: { kind: "keyer", reason: "unlisted", detail: "runner threw" },
    },
    state: {
      state: "not determined",
      why: { kind: "keyer", reason: "unlisted", detail: "runner threw" },
    },
    status: { state: "not determined", reason: "unlisted: runner threw" },
    proof: unknownProof("runner threw"),
  },
  {
    // W8 / Rule 2 (keyer changed): status-at-report.ts:146; proof-side.ts:204
    name: "Rule 2: keyer changed",
    side: { source: "checkout", commit: COMMIT },
    file: {
      listing: {
        kind: "keyer",
        reason: "changed",
        detail: "install changed the checkout: package-lock.json",
      },
    },
    state: {
      state: "not comparable",
      why: { kind: "keyer changed", detail: "install changed the checkout: package-lock.json" },
    },
    status: {
      state: "not comparable",
      reason: "install changed the checkout: package-lock.json",
    },
    proof: unknownProof("install changed the checkout: package-lock.json"),
  },
  {
    // W3 (open failed): status-at-commit-rows.ts:190 (status-at-unlisted.ts:58); proof-green.ts:231
    name: "W3: listing incomplete (open failed)",
    side: {
      source: "daemon",
      commit: COMMIT,
      setup: { phase: "ready" },
      unlisted: { kind: "open failed", detail: "vitest failed to start" },
    },
    file: { inCommit: true, listing: { kind: "unlisted" } },
    state: {
      state: "not determined",
      why: {
        kind: "listing incomplete",
        why: { kind: "open failed", detail: "vitest failed to start" },
      },
    },
    status: {
      state: "not determined",
      reason: `its commit daemon at ${AT}: could not open its runners: vitest failed to start; run the same squeal status --at --run again to wake it`,
    },
    proof: unknownProof(
      `its commit daemon at ${AT}: could not open its runners: vitest failed to start; run the same squeal proof again to wake it`,
    ),
  },
  {
    // W3 (dormant): status-at-commit-rows.ts:190 (status-at-unlisted.ts:41); proof-green.ts:231
    name: "W3: listing incomplete (remote dormant)",
    side: {
      source: "daemon",
      commit: COMMIT,
      setup: { phase: "ready" },
      unlisted: { kind: "dormant", pools: null },
    },
    file: { inCommit: true, listing: { kind: "unlisted" } },
    state: {
      state: "not determined",
      why: { kind: "listing incomplete", why: { kind: "dormant", pools: null } },
    },
    status: {
      state: "not determined",
      reason: `its commit daemon at ${AT}: tests not listed: remote dormant; run the same squeal status --at --run again to wake it`,
    },
    proof: unknownProof(
      `its commit daemon at ${AT}: tests not listed: remote dormant; run the same squeal proof again to wake it`,
    ),
  },
  {
    // W3 (lease wait): status-at-commit-rows.ts:190 (status-at-unlisted.ts:41); proof-green.ts:231
    name: "W3: listing incomplete (waiting for lease)",
    side: {
      source: "daemon",
      commit: COMMIT,
      setup: { phase: "ready" },
      unlisted: { kind: "dormant", pools: "local 2/2, lan-1 unreachable" },
    },
    file: { inCommit: true, listing: { kind: "unlisted" } },
    state: {
      state: "not determined",
      why: {
        kind: "listing incomplete",
        why: { kind: "dormant", pools: "local 2/2, lan-1 unreachable" },
      },
    },
    status: {
      state: "not determined",
      reason: `its commit daemon at ${AT}: tests not listed: remote dormant, waiting for a lease (local 2/2, lan-1 unreachable); they run once one is free; run the same squeal status --at --run again to wake it`,
    },
    proof: unknownProof(
      `its commit daemon at ${AT}: tests not listed: remote dormant, waiting for a lease (local 2/2, lan-1 unreachable); they run once one is free; run the same squeal proof again to wake it`,
    ),
  },
  {
    // W3 + W19 (remote outage in listing): status-at-unlisted.ts:64; proof-green.ts:231
    name: "W3 + W19: listing incomplete (remote outage with nextCheck and worktree root)",
    side: {
      source: "daemon",
      commit: COMMIT,
      setup: { phase: "ready" },
      unlisted: {
        kind: "outage",
        outage: {
          remote: "cmd:lan-1",
          state: "refused",
          reason: "slow disk",
          since: "2026-11-30T10:00:00Z",
          nextCheck: { at: "2026-11-30T10:05:00Z", force: true },
        },
        root: TREE_ROOT,
      },
    },
    file: { inCommit: true, listing: { kind: "unlisted" } },
    state: {
      state: "not determined",
      why: {
        kind: "listing incomplete",
        why: {
          kind: "outage",
          outage: {
            remote: "cmd:lan-1",
            state: "refused",
            reason: "slow disk",
            since: "2026-11-30T10:00:00Z",
            nextCheck: { at: "2026-11-30T10:05:00Z", force: true },
          },
          root: TREE_ROOT,
        },
      },
    },
    status: {
      state: "not determined",
      reason: `its commit daemon at ${AT}: tests not listed: remote cmd:lan-1 refused since 2026-11-30T10:00:00Z (slow disk); nothing runs here in its place (whenLost "not-run"); its disk is measured again at the first run or wait from 2026-11-30T10:05:00Z, or at once by the next call after \`squeal remote sleep /tmp/commit-wt\`; run the same squeal status --at --run again to wake it`,
    },
    proof: unknownProof(
      `its commit daemon at ${AT}: tests not listed: remote cmd:lan-1 refused since 2026-11-30T10:00:00Z (slow disk); nothing runs here in its place (whenLost "not-run"); its disk is measured again at the first run or wait from 2026-11-30T10:05:00Z, or at once by the next call after \`squeal remote sleep /tmp/commit-wt\`; run the same squeal proof again to wake it`,
    ),
  },
  {
    // W13: status-at-commit-rows.ts:191; proof-green-run.ts:144
    name: "W13: row gone after the ask",
    side: { source: "daemon", commit: COMMIT, setup: { phase: "ready" } },
    file: { inCommit: true, listing: { kind: "unlisted", wasListed: true } },
    state: { state: "not determined", why: { kind: "no longer listed" } },
    status: {
      state: "not determined",
      reason: `its commit daemon lists no such test file at ${AT}`,
    },
    proof: unknownProof("its commit daemon no longer lists it"),
  },
  {
    // W2 (daemon): status-at-commit-rows.ts:191; proof-green.ts:180
    name: "W2: not listed on daemon, listing complete",
    side: { source: "daemon", commit: COMMIT, setup: { phase: "ready" } },
    file: { inCommit: true, listing: { kind: "unlisted" } },
    state: { state: "not determined", why: { kind: "no runner lists it", source: "daemon" } },
    status: {
      state: "not determined",
      reason: `its commit daemon lists no such test file at ${AT}`,
    },
    proof: unknownProof(`no runner lists it at ${AT}`),
  },
  {
    // W2 (checkout): status-at-commit.ts:109; proof-side.ts:207
    name: "W2: not listed in checkout, listing complete",
    side: { source: "checkout", commit: COMMIT },
    file: { inCommit: true, listing: { kind: "unlisted" } },
    state: { state: "not determined", why: { kind: "no runner lists it", source: "checkout" } },
    status: { state: "not determined", reason: `no runner lists it at ${AT}` },
    proof: unknownProof(`no runner lists it at ${AT}`),
  },
  {
    // W19 (sideOutageText on checkout keyer): proof-side.ts:209
    name: "W19: remote outage in checkout keyer detail",
    side: { source: "checkout", commit: COMMIT },
    file: {
      listing: {
        kind: "keyer",
        reason: "unlisted",
        detail: 'remote cmd:lan-1 refused: slow disk; not planned here (whenLost "not-run")',
      },
    },
    state: {
      state: "not determined",
      why: {
        kind: "keyer",
        reason: "unlisted",
        detail: 'remote cmd:lan-1 refused: slow disk; not planned here (whenLost "not-run")',
      },
    },
    status: {
      state: "not determined",
      reason:
        'unlisted: remote cmd:lan-1 refused: slow disk; not planned here (whenLost "not-run")',
    },
    proof: unknownProof(
      'remote cmd:lan-1 refused: slow disk; not planned here (whenLost "not-run"); the side stays unknown; run the proof again once the remote is ready',
    ),
  },
  {
    // W19 (blockedTexts per-file outage suffix): proof-green.ts:233-239
    name: "W19: remote outage suffix on daemon unlisted in proof",
    side: { source: "daemon", commit: COMMIT, setup: { phase: "ready" } },
    file: { inCommit: true, listing: { kind: "unlisted" } },
    state: { state: "not determined", why: { kind: "no runner lists it", source: "daemon" } },
    status: {
      state: "not determined",
      reason: `its commit daemon lists no such test file at ${AT}`,
    },
    proof: unknownProof(
      `no runner lists it at ${AT}: remote cmd:lan-1 unreachable since 2026-11-30T10:00:00Z (the host ended); nothing runs here in its place (whenLost "not-run"); the side stays unknown; run the proof again once the remote is ready`,
    ),
    proofContext: {
      outage: {
        remote: "cmd:lan-1",
        state: "unreachable",
        reason: "the host ended",
        since: "2026-11-30T10:00:00Z",
      },
    },
  },
  {
    // W21 (unlisted absent in changed checkout): status-at-commit.ts:103,107
    name: "W21: absent unlisted file in a changed checkout is absent, not changed",
    side: {
      source: "checkout",
      commit: COMMIT,
      changed: { path: "package-lock.json", by: "install" },
    },
    file: { inCommit: false, listing: { kind: "unlisted" } },
    state: { state: "absent" },
    status: { state: "absent" },
    proof: unknownProof(`test/a.test.ts does not exist at ${AT}`),
  },
  {
    // W21 (unlisted present in changed checkout): status-at-commit.ts:103,109
    name: "W21: present unlisted file in a changed checkout is not determined, not changed",
    side: {
      source: "checkout",
      commit: COMMIT,
      changed: { path: "package-lock.json", by: "install" },
    },
    file: { inCommit: true, listing: { kind: "unlisted" } },
    state: { state: "not determined", why: { kind: "no runner lists it", source: "checkout" } },
    status: { state: "not determined", reason: `no runner lists it at ${AT}` },
    proof: unknownProof(`no runner lists it at ${AT}`),
  },

  // --- Rule 3: Key (rule 4) ---
  {
    // W1 (at open): status-at-commit-rows.ts:133; proof-green-rows.ts:41
    name: "W1: daemon could not key it (at open)",
    side: { source: "daemon", commit: COMMIT, setup: { phase: "ready" } },
    file: { listing: { kind: "unkeyed", at: "open" } },
    state: { state: "not determined", why: { kind: "unkeyed", at: "open" } },
    status: { state: "not determined", reason: "its commit daemon could not key it" },
    proof: unknownProof("its commit daemon could not key it (a runner call failed there)"),
  },
  {
    // W1 + W19 (at open, with storeOutage suffix): proof-green.ts:238-239
    name: "W1 + W19: daemon unkeyed at open with remote outage suffix in proof",
    side: { source: "daemon", commit: COMMIT, setup: { phase: "ready" } },
    file: { listing: { kind: "unkeyed", at: "open" } },
    state: { state: "not determined", why: { kind: "unkeyed", at: "open" } },
    status: { state: "not determined", reason: "its commit daemon could not key it" },
    proof: unknownProof(
      'its commit daemon could not key it (a runner call failed there): remote cmd:lan-1 refused (slow disk); nothing runs here in its place (whenLost "not-run"); the side stays unknown; run the proof again once the remote is ready',
    ),
    proofContext: {
      outage: {
        remote: "cmd:lan-1",
        state: "refused",
        reason: "slow disk",
        since: null,
      },
    },
  },
  {
    // W1 (at read): status-at-commit-rows.ts:133; proof-green-run.ts:145
    name: "W1: daemon could not key it (at read)",
    side: { source: "daemon", commit: COMMIT, setup: { phase: "ready" } },
    file: { listing: { kind: "unkeyed", at: "read" } },
    state: { state: "not determined", why: { kind: "unkeyed", at: "read" } },
    status: { state: "not determined", reason: "its commit daemon could not key it" },
    proof: unknownProof("its commit daemon could not key it"),
  },
  {
    // W16: proof-green-rows.ts:43
    name: "W16: closure not stored for key",
    side: { source: "daemon", commit: COMMIT, setup: { phase: "ready" } },
    file: { listing: { kind: "keyed", key: KEY }, closureNotStored: true },
    state: { state: "not determined", why: { kind: "closure not stored" } },
    status: {
      state: "not determined",
      reason: "its closure at the commit is not stored for its key",
    },
    proof: unknownProof("its closure at the commit is not stored for its key"),
  },

  // --- Rule 4: Changed tree (rule 1, checkout) ---
  {
    // W10 (status --at, git changed): status-at-commit.ts:104 (at-keys-walk.ts:81)
    name: "W10: keyed file in changed checkout (onChanged: not comparable)",
    side: {
      source: "checkout",
      commit: COMMIT,
      changed: { path: "src/a.ts", by: "git" },
      onChanged: "not comparable",
    },
    file: { listing: { kind: "keyed", key: KEY } },
    state: {
      state: "not comparable",
      why: { kind: "changed", changed: { path: "src/a.ts", by: "git" }, condition: false },
    },
    status: { state: "not comparable", reason: "git's checkout rules changed src/a.ts" },
    proof: unknownProof("git's checkout rules changed src/a.ts"),
  },
  {
    // W10 (unconditioned proof): proof-side.ts:157,165; proof-run.ts:164
    name: "W10: keyed file in changed checkout (onChanged: run unstored, skips stored results)",
    side: {
      source: "checkout",
      commit: COMMIT,
      changed: { path: "src/a.ts", by: "install" },
      onChanged: "run unstored",
      stored: "reusable",
    },
    file: {
      listing: { kind: "keyed", key: KEY },
      records: [{ record: PASS_OWN, byTree: false }],
    },
    state: { state: "to run", key: KEY, store: false },
    status: { state: "no result", key: KEY },
    proof: unknownProof("not run (not needed)"),
  },
  {
    // W10 (conditioned proof): proof-side.ts:140-149
    name: "W10: keyed file in changed checkout under a condition",
    side: {
      source: "checkout",
      commit: COMMIT,
      changed: { path: "src/a.ts", by: "install" },
      onChanged: "not comparable (condition)",
    },
    file: { listing: { kind: "keyed", key: KEY } },
    state: {
      state: "not comparable",
      why: { kind: "changed", changed: { path: "src/a.ts", by: "install" }, condition: true },
    },
    status: { state: "not comparable", reason: "install changed the checkout: src/a.ts" },
    proof: unknownProof(
      "install changed the checkout: src/a.ts; the condition is not known to hold",
    ),
  },

  // --- Rule 5: Closure (rule 2) ---
  {
    // W11 / D5.2 (missing import): proof-side.ts:154-155
    name: "Rule 5 (D5.2): test imports a source absent at code commit",
    side: { source: "checkout", commit: COMMIT },
    file: {
      listing: { kind: "keyed", key: KEY },
      missingImport: { path: "src/new.ts", code: COMMIT },
      needs: "dist/gen.js",
    },
    state: { state: "not comparable", why: { kind: "imports", path: "src/new.ts", code: COMMIT } },
    status: { state: "not comparable", reason: `imports src/new.ts, absent at ${AT}` },
    proof: unknownProof(`imports src/new.ts, absent at ${AT}`),
  },
  {
    // W11 (call's own needsOf check): proof-side.ts:156; proof-green.ts:147
    name: "W11: needs a path git does not hold (call's own check)",
    side: { source: "checkout", commit: COMMIT },
    file: { listing: { kind: "keyed", key: KEY }, needs: "dist/gen.js" },
    state: { state: "not comparable", why: { kind: "needs", path: "dist/gen.js" } },
    status: { state: "not comparable", reason: "needs dist/gen.js" },
    proof: unknownProof("needs dist/gen.js"),
  },
  {
    // W11 (daemon's refusal text): status-at-commit-rows.ts:129; proof-green-run.ts:143
    name: "W11: needs a path git does not hold (daemon's refusal)",
    side: { source: "daemon", commit: COMMIT, setup: { phase: "ready" } },
    file: {
      listing: { kind: "keyed", key: KEY },
      daemonRefused: `it needs dist/gen.js, which git does not hold at ${AT}`,
    },
    state: {
      state: "not comparable",
      why: {
        kind: "daemon refused",
        text: `it needs dist/gen.js, which git does not hold at ${AT}`,
      },
    },
    status: {
      state: "not comparable",
      reason: `it needs dist/gen.js, which git does not hold at ${AT}`,
    },
    proof: unknownProof(`it needs dist/gen.js, which git does not hold at ${AT}`),
  },

  // --- Rule 6: Folder (rule 3) ---
  {
    // W12 (only foreign records): status-at-commit-rows.ts:111,135; proof-green-run.ts:148-149
    name: "W12: folder reader with only another tree's result",
    side: { source: "daemon", commit: COMMIT, setup: { phase: "ready" } },
    file: {
      listing: { kind: "keyed", key: KEY },
      ownOnly: "its closure lists test/fixtures/; only the commit worktree's own result counts",
      records: [{ record: PASS_OTHER, byTree: false }],
    },
    state: {
      state: "not comparable",
      why: {
        kind: "own only",
        text: "its closure lists test/fixtures/; only the commit worktree's own result counts",
      },
    },
    status: {
      state: "not comparable",
      reason: "its closure lists test/fixtures/; only the commit worktree's own result counts",
    },
    proof: unknownProof(
      "its closure lists test/fixtures/; only the commit worktree's own result counts",
    ),
  },
  {
    // W12 (own + foreign records: only own counts): status-at-commit-rows.ts:110-111; proof-green-run.ts:150
    name: "W12: folder reader keeps only the commit worktree's own records",
    side: { source: "daemon", commit: COMMIT, setup: { phase: "ready" } },
    file: {
      listing: { kind: "keyed", key: KEY },
      ownOnly: "its closure lists test/fixtures/; only the commit worktree's own result counts",
      records: [
        { record: PASS_OWN, byTree: false },
        { record: PASS_COMMIT, byTree: true },
      ],
      queued: true,
    },
    state: {
      state: "result",
      key: KEY,
      records: [PASS_COMMIT],
      byTree: true,
      ranHere: true,
    },
    status: {
      state: "pass",
      key: KEY,
      origin: { kind: "commit", worktreeId: COMMIT_WT, commit: COMMIT },
    },
    proof: {
      end: { end: "pass" },
      from: "run",
      stored: true,
      notStored: null,
      runs: 1,
    },
  },
  {
    // Rule 6 (folder reader with zero records falls through to rule 7): status-at-commit-rows.ts:111
    name: "Rule 6: folder reader with no records is no result, not own only",
    side: { source: "daemon", commit: COMMIT, setup: { phase: "ready" } },
    file: {
      listing: { kind: "keyed", key: KEY },
      ownOnly: "its closure lists test/fixtures/; only the commit worktree's own result counts",
      records: [],
    },
    state: { state: "no result", key: KEY },
    status: { state: "no result", key: KEY },
    proof: unknownProof("not run (not needed)"),
  },

  // --- Rule 7: Records, ask/budget, pending, project setup, kept, not selected, to run / no result ---
  {
    // W18 (commit tree wrote it, queued here): status-at-commit-rows.ts:137-138; proof-green-run.ts:153-161
    name: "W18: commit tree wrote result and ask queued it",
    side: { source: "daemon", commit: COMMIT, setup: { phase: "ready" } },
    file: {
      listing: { kind: "keyed", key: KEY },
      records: [{ record: PASS_COMMIT, byTree: true }],
      queued: true,
    },
    state: {
      state: "result",
      key: KEY,
      records: [PASS_COMMIT],
      byTree: true,
      ranHere: true,
    },
    status: {
      state: "pass",
      key: KEY,
      origin: { kind: "commit", worktreeId: COMMIT_WT, commit: COMMIT },
    },
    proof: {
      end: { end: "pass" },
      from: "run",
      stored: true,
      notStored: null,
      runs: 1,
    },
  },
  {
    // W18 (commit tree wrote it, not queued by this call): status-at-commit-rows.ts:137-138; proof-green-run.ts:153
    name: "W18: commit tree wrote result earlier (not queued here)",
    side: { source: "daemon", commit: COMMIT, setup: { phase: "ready" } },
    file: {
      listing: { kind: "keyed", key: KEY },
      records: [{ record: PASS_COMMIT, byTree: true }],
      queued: false,
    },
    state: {
      state: "result",
      key: KEY,
      records: [PASS_COMMIT],
      byTree: true,
      ranHere: false,
    },
    status: {
      state: "pass",
      key: KEY,
      origin: { kind: "commit", worktreeId: COMMIT_WT, commit: COMMIT },
    },
    proof: {
      end: { end: "pass" },
      from: "store",
      stored: true,
      notStored: null,
      runs: 0,
    },
  },
  {
    // W18 (caller's own worktree wrote it, even when queued): status-at-report.ts:154; proof-green-run.ts:153
    name: "W18: caller's own worktree wrote result (not commit tree)",
    side: { source: "daemon", commit: COMMIT, setup: { phase: "ready" } },
    file: {
      listing: { kind: "keyed", key: KEY },
      records: [{ record: PASS_OWN, byTree: false }],
      queued: true,
    },
    state: {
      state: "result",
      key: KEY,
      records: [PASS_OWN],
      byTree: false,
      ranHere: false,
    },
    status: {
      state: "pass",
      key: KEY,
      origin: { kind: "own", worktreeId: OWN, commit: COMMIT },
    },
    proof: {
      end: { end: "pass" },
      from: "store",
      stored: true,
      notStored: null,
      runs: 0,
    },
  },
  {
    // W18 (another worktree wrote it): status-at-report.ts:154; proof-green.ts:148
    name: "W18: another worktree wrote result",
    side: { source: "daemon", commit: COMMIT, setup: { phase: "ready" } },
    file: {
      listing: { kind: "keyed", key: KEY },
      records: [{ record: PASS_OTHER, byTree: false }],
    },
    state: {
      state: "result",
      key: KEY,
      records: [PASS_OTHER],
      byTree: false,
      ranHere: false,
    },
    status: {
      state: "pass",
      key: KEY,
      origin: { kind: "worktree", worktreeId: OTHER, commit: COMMIT },
    },
    proof: {
      end: { end: "pass" },
      from: "store",
      stored: true,
      notStored: null,
      runs: 0,
    },
  },
  {
    // W18 (mixed records: newest is own, older is commit tree, queued): status-at-commit-rows.ts:137; proof-green-run.ts:153
    name: "W18: mixed records (newest by own, older by commit tree, queued)",
    side: { source: "daemon", commit: COMMIT, setup: { phase: "ready" } },
    file: {
      listing: { kind: "keyed", key: KEY },
      records: [
        { record: PASS_COMMIT, byTree: true },
        { record: PASS_OWN, byTree: false },
      ],
      queued: true,
    },
    state: {
      state: "result",
      key: KEY,
      records: [PASS_COMMIT, PASS_OWN],
      byTree: false,
      ranHere: true,
    },
    status: {
      state: "pass",
      key: KEY,
      origin: { kind: "own", worktreeId: OWN, commit: COMMIT },
    },
    proof: {
      end: { end: "pass" },
      from: "run",
      stored: true,
      notStored: null,
      runs: 1,
    },
  },
  {
    // W17 (stored: "any", failure without stage): status-at-report.ts:136; proof-green.ts:148
    name: "W17: stored failure with no stage is read when stored policy is any",
    side: { source: "daemon", commit: COMMIT, setup: { phase: "ready" }, stored: "any" },
    file: {
      listing: { kind: "keyed", key: KEY },
      records: [{ record: FAIL_OWN, byTree: false }],
      lacksStage: true,
    },
    state: {
      state: "result",
      key: KEY,
      records: [FAIL_OWN],
      byTree: false,
      ranHere: false,
    },
    status: {
      state: "fail",
      key: KEY,
      origin: { kind: "own", worktreeId: OWN, commit: COMMIT },
      failed: ["adds numbers"],
    },
    proof: {
      end: {
        end: "fail",
        failures: [
          {
            test: "adds numbers",
            errors: [
              {
                name: "AssertionError",
                message: "expected 1 to be 2",
                stack: null,
                location: null,
                diff: null,
              },
            ],
          },
        ],
      },
      from: "store",
      stored: true,
      notStored: null,
      runs: 0,
    },
  },
  {
    // W17 (stored: "reusable", failure without stage on checkout): proof-side.ts:157,233
    name: "W17: stored failure with no stage runs again on checkout when stored policy is reusable",
    side: { source: "checkout", commit: COMMIT, stored: "reusable" },
    file: {
      listing: { kind: "keyed", key: KEY },
      records: [{ record: FAIL_OWN, byTree: false }],
      lacksStage: true,
    },
    state: { state: "to run", key: KEY, store: true },
    status: { state: "no result", key: KEY },
    proof: unknownProof("not run (not needed)"),
  },
  {
    // W17 (stored: "none", conditioned/repeated checkout): proof-side.ts:127,157
    name: "W17: stored policy none skips stored records and runs unstored",
    side: { source: "checkout", commit: COMMIT, stored: "none" },
    file: {
      listing: { kind: "keyed", key: KEY },
      records: [{ record: PASS_OWN, byTree: false }],
    },
    state: { state: "to run", key: KEY, store: false },
    status: { state: "no result", key: KEY },
    proof: unknownProof("not run (not needed)"),
  },
  {
    // W22 (ask refused): status-at-commit-ask.ts:90; proof-green-run.ts:62
    name: "W22: ask refused",
    side: { source: "daemon", commit: COMMIT, setup: { phase: "ready" } },
    file: {
      listing: { kind: "keyed", key: KEY },
      ask: { why: "refused", text: "busy" },
    },
    state: { state: "not determined", why: { kind: "ask", why: "refused", text: "busy" } },
    status: { state: "not determined", reason: "busy" },
    proof: unknownProof(`its commit daemon at ${AT} took no run: busy`),
  },
  {
    // W22 (ask not kept, no problem text): proof-green-run.ts:66
    name: "W22: ask not kept (no problem text)",
    side: { source: "daemon", commit: COMMIT, setup: { phase: "ready" } },
    file: {
      listing: { kind: "keyed", key: KEY },
      ask: { why: "not kept", text: null },
    },
    state: { state: "not determined", why: { kind: "ask", why: "not kept", text: null } },
    status: { state: "not determined", reason: `its commit daemon at ${AT} kept no ask` },
    proof: unknownProof(`its commit daemon at ${AT} kept no ask`),
  },
  {
    // W22 (ask not kept, with read problem): proof-green-run.ts:66
    name: "W22: ask not kept (with read problem)",
    side: { source: "daemon", commit: COMMIT, setup: { phase: "ready" } },
    file: {
      listing: { kind: "keyed", key: KEY },
      ask: { why: "not kept", text: "socket closed" },
    },
    state: {
      state: "not determined",
      why: { kind: "ask", why: "not kept", text: "socket closed" },
    },
    status: { state: "not determined", reason: "socket closed" },
    proof: unknownProof("socket closed"),
  },
  {
    // W22 (ask failed, no text): status-at-commit-ask.ts:244; proof-green-run.ts:68
    name: "W22: ask failed (no text)",
    side: { source: "daemon", commit: COMMIT, setup: { phase: "ready" } },
    file: {
      listing: { kind: "keyed", key: KEY },
      ask: { why: "failed", text: null },
    },
    state: { state: "not determined", why: { kind: "ask", why: "failed", text: null } },
    status: { state: "not determined", reason: "the ask failed" },
    proof: unknownProof("the commit daemon's ask failed"),
  },
  {
    // W22 (ask failed, with text): status-at-commit-ask.ts:244; proof-green-run.ts:68
    name: "W22: ask failed (with text)",
    side: { source: "daemon", commit: COMMIT, setup: { phase: "ready" } },
    file: {
      listing: { kind: "keyed", key: KEY },
      ask: { why: "failed", text: "runner crashed" },
    },
    state: { state: "not determined", why: { kind: "ask", why: "failed", text: "runner crashed" } },
    status: { state: "not determined", reason: "runner crashed" },
    proof: unknownProof("runner crashed"),
  },
  {
    // W22 / Rule 7 (budget expired before ask): proof-green-run.ts:57
    name: "Rule 7: budget expired before ask",
    side: { source: "daemon", commit: COMMIT, setup: { phase: "ready" } },
    file: { listing: { kind: "keyed", key: KEY }, budget: true },
    state: { state: "not run", why: { kind: "budget" } },
    status: { state: "not run", reason: "budget" },
    proof: unknownProof("not run (budget)"),
  },
  {
    // W15 (queued): status-at-commit-rows.ts:143; status-at-after.ts:44; proof-green-run.ts:162-163
    name: "W15: still queued at end of wait",
    side: { source: "daemon", commit: COMMIT, setup: { phase: "ready" } },
    file: { listing: { kind: "keyed", key: KEY }, pending: "queued" },
    state: { state: "pending", key: KEY, phase: "queued" },
    status: { state: "no result", key: KEY, pending: "queued" },
    proof: unknownProof("not run (budget)"),
  },
  {
    // W15 (running): status-at-commit-rows.ts:143; status-at-after.ts:47; proof-green-run.ts:162-163
    name: "W15: still running at end of wait",
    side: { source: "daemon", commit: COMMIT, setup: { phase: "ready" } },
    file: { listing: { kind: "keyed", key: KEY }, pending: "running" },
    state: { state: "pending", key: KEY, phase: "running" },
    status: { state: "no result", key: KEY, pending: "running" },
    proof: unknownProof("not run (budget)"),
  },
  {
    // Rule 7 order: pending beats projectSetup and stale kept summary (status-at-after.ts:44-66; proof-green-run.ts:162-164)
    name: "Rule 7 order: queued again beats stale unknown summary and project setup",
    side: { source: "daemon", commit: COMMIT, setup: { phase: "ready" } },
    file: {
      listing: { kind: "keyed", key: KEY },
      pending: "queued",
      projectSetup: { group: "unit", text: "old setup failure" },
      kept: { kind: "summary", summary: "stale unknown summary" },
    },
    state: { state: "pending", key: KEY, phase: "queued" },
    status: { state: "no result", key: KEY, pending: "queued" },
    proof: unknownProof("not run (budget)"),
  },
  {
    // W23: status-at-after.ts:60-61
    name: "W23: project setup failed in daemon",
    side: { source: "daemon", commit: COMMIT, setup: { phase: "ready" } },
    file: {
      listing: { kind: "keyed", key: KEY },
      projectSetup: { group: "unit", text: "beforeAll threw" },
      kept: { kind: "summary", summary: "stale unknown summary" },
    },
    state: { state: "not run", why: { kind: "setup", text: "beforeAll threw", group: "unit" } },
    status: { state: "not run", reason: "setup", setup: "unit: beforeAll threw" },
    proof: unknownProof("unit: beforeAll threw"),
  },
  {
    // W14 (with unknown summary): status-at-after.ts:66; proof-green-run.ts:164
    name: "W14: daemon kept no result after wait (with summary)",
    side: { source: "daemon", commit: COMMIT, setup: { phase: "ready" } },
    file: {
      listing: { kind: "keyed", key: KEY },
      kept: { kind: "summary", summary: "runner exited 1" },
    },
    state: {
      state: "not determined",
      why: { kind: "kept", why: { kind: "summary", summary: "runner exited 1" } },
    },
    status: { state: "not determined", reason: "its run kept no result: runner exited 1" },
    proof: unknownProof("its commit daemon kept no result for it"),
  },
  {
    // W14 (without summary): status-at-commit-rows.ts:146; proof-green-run.ts:164
    name: "W14: daemon kept no result after wait (without summary)",
    side: { source: "daemon", commit: COMMIT, setup: { phase: "ready" } },
    file: {
      listing: { kind: "keyed", key: KEY },
      kept: { kind: "no result", key: KEY },
    },
    state: {
      state: "not determined",
      why: { kind: "kept", why: { kind: "no result", key: KEY } },
    },
    status: { state: "no result", key: KEY },
    proof: unknownProof("its commit daemon kept no result for it"),
  },
  {
    // W24 (complete closure): status-at-commit-rows.ts:144-145
    name: "W24: change did not select it (complete closure)",
    side: { source: "daemon", commit: COMMIT, setup: { phase: "ready" }, selection: true },
    file: { listing: { kind: "keyed", key: KEY }, queued: false, closure: "complete" },
    state: { state: "not selected", key: KEY, closure: "complete" },
    status: { state: "no result", key: KEY, notSelected: true, closure: "complete" },
    proof: unknownProof("not run (not needed)"),
  },
  {
    // W24 (unchecked default closure): status-at-commit-rows.ts:116,144-145
    name: "W24: change did not select it (unchecked closure)",
    side: { source: "daemon", commit: COMMIT, setup: { phase: "ready" }, selection: true },
    file: { listing: { kind: "keyed", key: KEY }, queued: false },
    state: { state: "not selected", key: KEY, closure: "unchecked" },
    status: { state: "no result", key: KEY, notSelected: true, closure: "unchecked" },
    proof: unknownProof("not run (not needed)"),
  },
  {
    // W20 (checkout, left undecided by body): proof-side.ts:206; status-at-report.ts:126
    name: "W20: checkout file with no stored result (left undecided by body)",
    side: { source: "checkout", commit: COMMIT },
    file: { listing: { kind: "keyed", key: KEY } },
    state: { state: "to run", key: KEY, store: true },
    status: { state: "no result", key: KEY },
    proof: unknownProof("not run (not needed)"),
  },
  {
    // W20 (daemon, left undecided by body): proof-green.ts:127; status-at-commit-rows.ts:146
    name: "W20: daemon file with no stored result (left undecided by body)",
    side: { source: "daemon", commit: COMMIT, setup: { phase: "ready" } },
    file: { listing: { kind: "keyed", key: KEY } },
    state: { state: "no result", key: KEY },
    status: { state: "no result", key: KEY },
    proof: unknownProof("not run (not needed)"),
  },
];

describe("commit-side decide and command words", () => {
  for (const row of rows) {
    it(row.name, () => {
      const state = decide(row.side, row.file);
      expect(state).toEqual(row.state);
      expect(statusWords(state, { commit: row.side.commit, own: OWN })).toEqual(row.status);
      expect(
        proofWords(state, { commit: row.side.commit, path: PATH, ...row.proofContext }),
      ).toEqual(row.proof);
    });
  }

  it("enforces exhaustiveness over CommitSideState and every reason union at compile time", () => {
    const check = () => {
      // @ts-expect-error unknown CommitSideState variant does not compile
      statusWords({ state: "invented" }, { commit: COMMIT, own: OWN });
      // @ts-expect-error unknown CommitSideState variant does not compile
      proofWords({ state: "invented" }, { commit: COMMIT, path: PATH });
      statusWords(
        // @ts-expect-error unknown NotComparable reason does not compile
        { state: "not comparable", why: { kind: "invented" } },
        { commit: COMMIT, own: OWN },
      );
      proofWords(
        // @ts-expect-error unknown NotComparable reason does not compile
        { state: "not comparable", why: { kind: "invented" } },
        { commit: COMMIT, path: PATH },
      );
      statusWords(
        // @ts-expect-error unknown NotDetermined reason does not compile
        { state: "not determined", why: { kind: "invented" } },
        { commit: COMMIT, own: OWN },
      );
      proofWords(
        // @ts-expect-error unknown NotDetermined reason does not compile
        { state: "not determined", why: { kind: "invented" } },
        { commit: COMMIT, path: PATH },
      );
      statusWords(
        // @ts-expect-error unknown Unreached reason does not compile
        { state: "not determined", why: { kind: "unreached", why: { kind: "invented" } } },
        { commit: COMMIT, own: OWN },
      );
      proofWords(
        // @ts-expect-error unknown Unreached reason does not compile
        { state: "not determined", why: { kind: "unreached", why: { kind: "invented" } } },
        { commit: COMMIT, path: PATH },
      );
      statusWords(
        // @ts-expect-error unknown UnlistedWhy reason does not compile
        { state: "not determined", why: { kind: "listing incomplete", why: { kind: "invented" } } },
        { commit: COMMIT, own: OWN },
      );
      proofWords(
        // @ts-expect-error unknown UnlistedWhy reason does not compile
        { state: "not determined", why: { kind: "listing incomplete", why: { kind: "invented" } } },
        { commit: COMMIT, path: PATH },
      );
      statusWords(
        // @ts-expect-error unknown KeptWhy reason does not compile
        { state: "not determined", why: { kind: "kept", why: { kind: "invented" } } },
        { commit: COMMIT, own: OWN },
      );
      proofWords(
        // @ts-expect-error unknown KeptWhy reason does not compile
        { state: "not determined", why: { kind: "kept", why: { kind: "invented" } } },
        { commit: COMMIT, path: PATH },
      );
    };
    expect(typeof check).toBe("function");
  });
});
