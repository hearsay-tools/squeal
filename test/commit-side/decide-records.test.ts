import {
  AT,
  COMMIT,
  COMMIT_WT,
  checkoutSide,
  daemonSide,
  FAIL_OWN,
  KEY,
  keyedFile,
  OTHER,
  OWN,
  PASS_COMMIT,
  PASS_OTHER,
  PASS_OWN,
  type Row,
  runTable,
  unknownProof,
} from "./helpers.js";

const PASS_STORE = {
  end: { end: "pass" as const },
  from: "store" as const,
  stored: true,
  notStored: null,
  runs: 0,
};
const PASS_RUN = {
  end: { end: "pass" as const },
  from: "run" as const,
  stored: true,
  notStored: null,
  runs: 1,
};

const rows: readonly Row[] = [
  {
    // W18 (commit tree wrote it, queued here): status-at-commit-rows.ts:137-138; proof-green-run.ts:153-161
    name: "W18: commit tree wrote result and ask queued it",
    side: daemonSide(),
    file: keyedFile({ records: [{ record: PASS_COMMIT, byTree: true }], queued: true }),
    state: { state: "result", key: KEY, records: [PASS_COMMIT], byTree: true, ranHere: true },
    status: {
      state: "pass",
      key: KEY,
      origin: { kind: "commit", worktreeId: COMMIT_WT, commit: COMMIT },
    },
    proof: PASS_RUN,
  },
  {
    // W18 (commit tree wrote it, not queued by this call): status-at-commit-rows.ts:137-138; proof-green-run.ts:153
    name: "W18: commit tree wrote result earlier (not queued here)",
    side: daemonSide(),
    file: keyedFile({ records: [{ record: PASS_COMMIT, byTree: true }], queued: false }),
    state: { state: "result", key: KEY, records: [PASS_COMMIT], byTree: true, ranHere: false },
    status: {
      state: "pass",
      key: KEY,
      origin: { kind: "commit", worktreeId: COMMIT_WT, commit: COMMIT },
    },
    proof: PASS_STORE,
  },
  {
    // W18 (caller's own worktree wrote it, even when queued): status-at-report.ts:154; proof-green-run.ts:153
    name: "W18: caller's own worktree wrote result (not commit tree)",
    side: daemonSide(),
    file: keyedFile({ records: [{ record: PASS_OWN, byTree: false }], queued: true }),
    state: { state: "result", key: KEY, records: [PASS_OWN], byTree: false, ranHere: false },
    status: { state: "pass", key: KEY, origin: { kind: "own", worktreeId: OWN, commit: COMMIT } },
    proof: PASS_STORE,
  },
  {
    // W18 (another worktree wrote it): status-at-report.ts:154; proof-green.ts:148
    name: "W18: another worktree wrote result",
    side: daemonSide(),
    file: keyedFile({ records: [{ record: PASS_OTHER, byTree: false }] }),
    state: { state: "result", key: KEY, records: [PASS_OTHER], byTree: false, ranHere: false },
    status: {
      state: "pass",
      key: KEY,
      origin: { kind: "worktree", worktreeId: OTHER, commit: COMMIT },
    },
    proof: PASS_STORE,
  },
  {
    // W18 (mixed records: newest is own, older is commit tree, queued): status-at-commit-rows.ts:137; proof-green-run.ts:153
    name: "W18: mixed records (newest by own, older by commit tree, queued)",
    side: daemonSide(),
    file: keyedFile({
      records: [
        { record: PASS_COMMIT, byTree: true },
        { record: PASS_OWN, byTree: false },
      ],
      queued: true,
    }),
    state: {
      state: "result",
      key: KEY,
      records: [PASS_COMMIT, PASS_OWN],
      byTree: false,
      ranHere: true,
    },
    status: { state: "pass", key: KEY, origin: { kind: "own", worktreeId: OWN, commit: COMMIT } },
    proof: PASS_RUN,
  },
  {
    // W17 (stored: "any", failure without stage): status-at-report.ts:136; proof-green.ts:148
    name: "W17: stored failure with no stage is read when stored policy is any",
    side: daemonSide({ stored: "any" }),
    file: keyedFile({ records: [{ record: FAIL_OWN, byTree: false }], lacksStage: true }),
    state: { state: "result", key: KEY, records: [FAIL_OWN], byTree: false, ranHere: false },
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
    side: checkoutSide({ stored: "reusable" }),
    file: keyedFile({ records: [{ record: FAIL_OWN, byTree: false }], lacksStage: true }),
    state: { state: "to run", key: KEY, store: true },
    status: { state: "no result", key: KEY },
    proof: unknownProof("not run (not needed)"),
  },
  {
    // W17 (stored: "none", conditioned/repeated checkout): proof-side.ts:127,157
    name: "W17: stored policy none skips stored records and runs unstored",
    side: checkoutSide({ stored: "none" }),
    file: keyedFile({ records: [{ record: PASS_OWN, byTree: false }] }),
    state: { state: "to run", key: KEY, store: false },
    status: { state: "no result", key: KEY },
    proof: unknownProof("not run (not needed)"),
  },
  {
    // W22 (ask refused): status-at-commit-ask.ts:90; proof-green-run.ts:62
    name: "W22: ask refused",
    side: daemonSide(),
    file: keyedFile({ ask: { why: "refused", text: "busy" } }),
    state: { state: "not determined", why: { kind: "ask", why: "refused", text: "busy" } },
    status: { state: "not determined", reason: "busy" },
    proof: unknownProof(`its commit daemon at ${AT} took no run: busy`),
  },
  {
    // W22 (ask not kept, no problem text): proof-green-run.ts:66
    name: "W22: ask not kept (no problem text)",
    side: daemonSide(),
    file: keyedFile({ ask: { why: "not kept", text: null } }),
    state: { state: "not determined", why: { kind: "ask", why: "not kept", text: null } },
    status: { state: "not determined", reason: `its commit daemon at ${AT} kept no ask` },
    proof: unknownProof(`its commit daemon at ${AT} kept no ask`),
  },
  {
    // W22 (ask not kept, with read problem): proof-green-run.ts:66
    name: "W22: ask not kept (with read problem)",
    side: daemonSide(),
    file: keyedFile({ ask: { why: "not kept", text: "socket closed" } }),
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
    side: daemonSide(),
    file: keyedFile({ ask: { why: "failed", text: null } }),
    state: { state: "not determined", why: { kind: "ask", why: "failed", text: null } },
    status: { state: "not determined", reason: "the ask failed" },
    proof: unknownProof("the commit daemon's ask failed"),
  },
  {
    // W22 (ask failed, with text): status-at-commit-ask.ts:244; proof-green-run.ts:68
    name: "W22: ask failed (with text)",
    side: daemonSide(),
    file: keyedFile({ ask: { why: "failed", text: "runner crashed" } }),
    state: { state: "not determined", why: { kind: "ask", why: "failed", text: "runner crashed" } },
    status: { state: "not determined", reason: "runner crashed" },
    proof: unknownProof("runner crashed"),
  },
  {
    // W22 / Rule 7 (budget expired before ask): proof-green-run.ts:57
    name: "Rule 7: budget expired before ask",
    side: daemonSide(),
    file: keyedFile({ budget: true }),
    state: { state: "not run", why: { kind: "budget" } },
    status: { state: "not run", reason: "budget" },
    proof: unknownProof("not run (budget)"),
  },
  {
    // W15 (queued): status-at-commit-rows.ts:143; status-at-after.ts:44; proof-green-run.ts:162-163
    name: "W15: still queued at end of wait",
    side: daemonSide(),
    file: keyedFile({ pending: "queued" }),
    state: { state: "pending", key: KEY, phase: "queued" },
    status: { state: "no result", key: KEY, pending: "queued" },
    proof: unknownProof("not run (budget)"),
  },
  {
    // W15 (running): status-at-commit-rows.ts:143; status-at-after.ts:47; proof-green-run.ts:162-163
    name: "W15: still running at end of wait",
    side: daemonSide(),
    file: keyedFile({ pending: "running" }),
    state: { state: "pending", key: KEY, phase: "running" },
    status: { state: "no result", key: KEY, pending: "running" },
    proof: unknownProof("not run (budget)"),
  },
  {
    // Rule 7 order: pending beats projectSetup and stale kept summary (status-at-after.ts:44-66; proof-green-run.ts:162-164)
    name: "Rule 7 order: queued again beats stale unknown summary and project setup",
    side: daemonSide(),
    file: keyedFile({
      pending: "queued",
      projectSetup: { group: "unit", text: "old setup failure" },
      kept: { kind: "summary", summary: "stale unknown summary" },
    }),
    state: { state: "pending", key: KEY, phase: "queued" },
    status: { state: "no result", key: KEY, pending: "queued" },
    proof: unknownProof("not run (budget)"),
  },
  {
    // W23: status-at-after.ts:60-61
    name: "W23: project setup failed in daemon",
    side: daemonSide(),
    file: keyedFile({
      projectSetup: { group: "unit", text: "beforeAll threw" },
      kept: { kind: "summary", summary: "stale unknown summary" },
    }),
    state: { state: "not run", why: { kind: "setup", text: "beforeAll threw", group: "unit" } },
    status: { state: "not run", reason: "setup", setup: "unit: beforeAll threw" },
    proof: unknownProof("unit: beforeAll threw"),
  },
  {
    // W14 (with unknown summary): status-at-after.ts:66; proof-green-run.ts:164
    name: "W14: daemon kept no result after wait (with summary)",
    side: daemonSide(),
    file: keyedFile({ kept: { kind: "summary", summary: "runner exited 1" } }),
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
    side: daemonSide(),
    file: keyedFile({ kept: { kind: "no result", key: KEY } }),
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
    side: daemonSide({ selection: true }),
    file: keyedFile({ queued: false, closure: "complete" }),
    state: { state: "not selected", key: KEY, closure: "complete" },
    status: { state: "no result", key: KEY, notSelected: true, closure: "complete" },
    proof: unknownProof("not run (not needed)"),
  },
  {
    // W24 (unchecked default closure): status-at-commit-rows.ts:116,144-145
    name: "W24: change did not select it (unchecked closure)",
    side: daemonSide({ selection: true }),
    file: keyedFile({ queued: false }),
    state: { state: "not selected", key: KEY, closure: "unchecked" },
    status: { state: "no result", key: KEY, notSelected: true, closure: "unchecked" },
    proof: unknownProof("not run (not needed)"),
  },
  {
    // W20 (checkout, left undecided by body): proof-side.ts:206; status-at-report.ts:126
    name: "W20: checkout file with no stored result (left undecided by body)",
    side: checkoutSide(),
    file: keyedFile(),
    state: { state: "to run", key: KEY, store: true },
    status: { state: "no result", key: KEY },
    proof: unknownProof("not run (not needed)"),
  },
  {
    // W20 (daemon, left undecided by body): proof-green.ts:127; status-at-commit-rows.ts:146
    name: "W20: daemon file with no stored result (left undecided by body)",
    side: daemonSide(),
    file: keyedFile(),
    state: { state: "no result", key: KEY },
    status: { state: "no result", key: KEY },
    proof: unknownProof("not run (not needed)"),
  },
];

runTable("commit-side decide: records and post-record rules", rows);
