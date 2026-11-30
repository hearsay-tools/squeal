import {
  AT,
  checkoutSide,
  daemonSide,
  type Row,
  runTable,
  TREE_ROOT,
  unknownProof,
  unlistedFile,
} from "./helpers.js";

const rows: readonly Row[] = [
  {
    // W9 (unlisted, absent from tree): status-at-commit.ts:107; status-at-commit-rows.ts:188; proof detail: null not reached by proof's adapters
    name: "W9: version lacks the file (unlisted)",
    side: checkoutSide(),
    file: unlistedFile({ inCommit: false }),
    state: { state: "absent", detail: null },
    status: { state: "absent" },
    proof: unknownProof(`does not exist at ${AT}`),
  },
  {
    // W9 / F3 (keyer absent, test commit differs from code commit): status-at-report.ts:144; proof-side.ts:203-204 (at-keys-checkout.ts:177-180)
    name: "W9 / F3: version lacks the file (keyer absent at test commit)",
    side: checkoutSide(),
    file: {
      listing: {
        kind: "keyer",
        reason: "absent",
        detail: "test/a.test.ts does not exist at deadbeef0",
      },
    },
    state: { state: "absent", detail: "test/a.test.ts does not exist at deadbeef0" },
    status: { state: "absent" },
    proof: unknownProof("test/a.test.ts does not exist at deadbeef0"),
  },
  {
    // W9 (keyer absent, worktree): status-at-report.ts:144; proof-side.ts:203-204 (at-keys-checkout.ts:178)
    name: "W9: version lacks the file (keyer absent, worktree)",
    side: checkoutSide(),
    file: {
      listing: {
        kind: "keyer",
        reason: "absent",
        detail: "test/a.test.ts does not exist in this worktree",
      },
    },
    state: { state: "absent", detail: "test/a.test.ts does not exist in this worktree" },
    status: { state: "absent" },
    proof: unknownProof("test/a.test.ts does not exist in this worktree"),
  },
  {
    // W8 (checkout failed): status-at-commit.ts:94,108; proof-side.ts:204,209
    name: "W8: checkout failed",
    side: checkoutSide({ checkoutFailed: { reason: "install", detail: "pnpm install exited 1" } }),
    file: unlistedFile(),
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
    side: checkoutSide(),
    file: { listing: { kind: "keyer", reason: "unlisted", detail: "runner threw" } },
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
    side: checkoutSide(),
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
    side: daemonSide({ unlisted: { kind: "open failed", detail: "vitest failed to start" } }),
    file: unlistedFile(),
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
    side: daemonSide({ unlisted: { kind: "dormant", pools: null } }),
    file: unlistedFile(),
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
    side: daemonSide({ unlisted: { kind: "dormant", pools: "local 2/2, lan-1 unreachable" } }),
    file: unlistedFile(),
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
    side: daemonSide({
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
    }),
    file: unlistedFile(),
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
    side: daemonSide(),
    file: unlistedFile({ listing: { kind: "unlisted", wasListed: true } }),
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
    side: daemonSide(),
    file: unlistedFile(),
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
    side: checkoutSide(),
    file: unlistedFile(),
    state: { state: "not determined", why: { kind: "no runner lists it", source: "checkout" } },
    status: { state: "not determined", reason: `no runner lists it at ${AT}` },
    proof: unknownProof(`no runner lists it at ${AT}`),
  },
  {
    // W19 (sideOutageText on checkout keyer): proof-side.ts:209
    name: "W19: remote outage in checkout keyer detail",
    side: checkoutSide(),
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
    side: daemonSide(),
    file: unlistedFile(),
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
    // W21 (unlisted absent in changed checkout): status-at-commit.ts:103,107; proof detail: null not reached by proof's adapters
    name: "W21: absent unlisted file in a changed checkout is absent, not changed",
    side: checkoutSide({ changed: { path: "package-lock.json", by: "install" } }),
    file: unlistedFile({ inCommit: false }),
    state: { state: "absent", detail: null },
    status: { state: "absent" },
    proof: unknownProof(`does not exist at ${AT}`),
  },
  {
    // W21 (unlisted present in changed checkout): status-at-commit.ts:103,109
    name: "W21: present unlisted file in a changed checkout is not determined, not changed",
    side: checkoutSide({ changed: { path: "package-lock.json", by: "install" } }),
    file: unlistedFile(),
    state: { state: "not determined", why: { kind: "no runner lists it", source: "checkout" } },
    status: { state: "not determined", reason: `no runner lists it at ${AT}` },
    proof: unknownProof(`no runner lists it at ${AT}`),
  },
];

runTable("commit-side decide: listing", rows);
