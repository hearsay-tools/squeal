import {
  AT,
  COMMIT,
  COMMIT_WT,
  checkoutSide,
  daemonSide,
  KEY,
  keyedFile,
  PASS_COMMIT,
  PASS_OTHER,
  PASS_OWN,
  type Row,
  runTable,
  unknownProof,
} from "./helpers.js";

// Real daemon text from storedReason (src/core/daemon/at-asks.ts:395).
const OWN_ONLY =
  "needs test/fixtures/: its stored result ran in another worktree, whose listing of it is not recorded";

const rows: readonly Row[] = [
  // --- Rule 3: Key (rule 4) ---
  {
    // W1 (at open): status-at-commit-rows.ts:133; proof-green-rows.ts:41
    name: "W1: daemon could not key it (at open)",
    side: daemonSide(),
    file: { listing: { kind: "unkeyed", at: "open" } },
    state: { state: "not determined", why: { kind: "unkeyed", at: "open" } },
    status: { state: "not determined", reason: "its commit daemon could not key it" },
    proof: unknownProof("its commit daemon could not key it (a runner call failed there)"),
  },
  {
    // W1 + W19 (at open, with storeOutage suffix): proof-green.ts:238-239
    name: "W1 + W19: daemon unkeyed at open with remote outage suffix in proof",
    side: daemonSide(),
    file: { listing: { kind: "unkeyed", at: "open" } },
    state: { state: "not determined", why: { kind: "unkeyed", at: "open" } },
    status: { state: "not determined", reason: "its commit daemon could not key it" },
    proof: unknownProof(
      'its commit daemon could not key it (a runner call failed there): remote cmd:lan-1 refused (slow disk); nothing runs here in its place (whenLost "not-run"); the side stays unknown; run the proof again once the remote is ready',
    ),
    proofContext: {
      outage: { remote: "cmd:lan-1", state: "refused", reason: "slow disk", since: null },
    },
  },
  {
    // W1 (at read): status-at-commit-rows.ts:133; proof-green-run.ts:145
    name: "W1: daemon could not key it (at read)",
    side: daemonSide(),
    file: { listing: { kind: "unkeyed", at: "read" } },
    state: { state: "not determined", why: { kind: "unkeyed", at: "read" } },
    status: { state: "not determined", reason: "its commit daemon could not key it" },
    proof: unknownProof("its commit daemon could not key it"),
  },
  {
    // W16: proof-green-rows.ts:43
    name: "W16: closure not stored for key",
    side: daemonSide(),
    file: keyedFile({ closureNotStored: true }),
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
    side: checkoutSide({ changed: { path: "src/a.ts", by: "git" }, onChanged: "not comparable" }),
    file: keyedFile(),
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
    side: checkoutSide({
      changed: { path: "src/a.ts", by: "install" },
      onChanged: "run unstored",
      stored: "reusable",
    }),
    file: keyedFile({ records: [{ record: PASS_OWN, byTree: false }] }),
    state: { state: "to run", key: KEY, store: false },
    status: { state: "no result", key: KEY },
    proof: unknownProof("not run (not needed)"),
  },
  {
    // W10 (conditioned proof): proof-side.ts:140-149
    name: "W10: keyed file in changed checkout under a condition",
    side: checkoutSide({
      changed: { path: "src/a.ts", by: "install" },
      onChanged: "not comparable (condition)",
    }),
    file: keyedFile(),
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
    side: checkoutSide(),
    file: keyedFile({ missingImport: { path: "src/new.ts", code: COMMIT }, needs: "dist/gen.js" }),
    state: { state: "not comparable", why: { kind: "imports", path: "src/new.ts", code: COMMIT } },
    status: { state: "not comparable", reason: `imports src/new.ts, absent at ${AT}` },
    proof: unknownProof(`imports src/new.ts, absent at ${AT}`),
  },
  {
    // W11 (call's own needsOf check): proof-side.ts:156; proof-green.ts:147
    name: "W11: needs a path git does not hold (call's own check)",
    side: checkoutSide(),
    file: keyedFile({ needs: "dist/gen.js" }),
    state: { state: "not comparable", why: { kind: "needs", path: "dist/gen.js" } },
    status: { state: "not comparable", reason: "needs dist/gen.js" },
    proof: unknownProof("needs dist/gen.js"),
  },
  {
    // W11 (daemon's refusal text): status-at-commit-rows.ts:129; proof-green-run.ts:143
    name: "W11: needs a path git does not hold (daemon's refusal)",
    side: daemonSide(),
    file: keyedFile({ daemonRefused: `it needs dist/gen.js, which git does not hold at ${AT}` }),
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
    side: daemonSide(),
    file: keyedFile({ ownOnly: OWN_ONLY, records: [{ record: PASS_OTHER, byTree: false }] }),
    state: { state: "not comparable", why: { kind: "own only", text: OWN_ONLY } },
    status: { state: "not comparable", reason: OWN_ONLY },
    proof: unknownProof(OWN_ONLY),
  },
  {
    // W12 (own + foreign records: only own counts): status-at-commit-rows.ts:110-111; proof-green-run.ts:150
    name: "W12: folder reader keeps only the commit worktree's own records",
    side: daemonSide(),
    file: keyedFile({
      ownOnly: OWN_ONLY,
      records: [
        { record: PASS_OWN, byTree: false },
        { record: PASS_COMMIT, byTree: true },
      ],
      queued: true,
    }),
    state: { state: "result", key: KEY, records: [PASS_COMMIT], byTree: true, ranHere: true },
    status: {
      state: "pass",
      key: KEY,
      origin: { kind: "commit", worktreeId: COMMIT_WT, commit: COMMIT },
    },
    proof: { end: { end: "pass" }, from: "run", stored: true, notStored: null, runs: 1 },
  },
  {
    // Rule 6 (folder reader with zero records falls through to rule 7): status-at-commit-rows.ts:111
    name: "Rule 6: folder reader with no records is no result, not own only",
    side: daemonSide(),
    file: keyedFile({ ownOnly: OWN_ONLY, records: [] }),
    state: { state: "no result", key: KEY },
    status: { state: "no result", key: KEY },
    proof: unknownProof("not run (not needed)"),
  },
];

runTable("commit-side decide: key, changed, closure, and folder", rows);
