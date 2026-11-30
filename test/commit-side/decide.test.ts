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
import type { AbsolutePath, RelativePath, WorktreeId } from "../../src/core/types/common.js";
import type { CheckKey } from "../../src/core/types/keys.js";

const COMMIT = "0123456789abcdef0123456789abcdef01234567";
const AT = COMMIT.slice(0, 9);
const OWN = "wt-own" as WorktreeId;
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
});
