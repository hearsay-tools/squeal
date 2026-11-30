import {
  COMMIT,
  COMMIT_WT,
  daemonSide,
  KEY,
  keyedFile,
  PASS_COMMIT,
  type Row,
  runTable,
  unknownProof,
} from "./helpers.js";

const STORED_KEY = "stored-key-9876543210fedcba";
const OTHER_KEY_REASON = `the daemon stored it at key ${STORED_KEY.slice(0, 12)}, not at this call's ${KEY.slice(0, 12)}`;

const rows: readonly Row[] = [
  {
    // Review 0.1.685 B1 (`status-at-after.ts:48-58`): later row moved to another key with stored results
    name: "B1 (otherKey): later row moved to another key with results (12-char slices)",
    side: daemonSide(),
    file: keyedFile({
      queued: true,
      otherKey: { stored: STORED_KEY, asked: KEY },
    }),
    state: {
      state: "not determined",
      why: { kind: "other key", stored: STORED_KEY, asked: KEY },
    },
    status: { state: "not determined", reason: OTHER_KEY_REASON },
    proof: unknownProof(OTHER_KEY_REASON),
  },
  {
    // Review 0.1.685 B1 (`status-at-commit-rows.ts:136-140`): readable result at early key beats otherKey and rowPending
    name: "B1 (order): readable result at early key beats otherKey and rowPending",
    side: daemonSide(),
    file: keyedFile({
      records: [{ record: PASS_COMMIT, byTree: true }],
      queued: true,
      otherKey: { stored: STORED_KEY, asked: KEY },
      rowPending: "running",
    }),
    state: { state: "result", key: KEY, records: [PASS_COMMIT], byTree: true, ranHere: true },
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
    // Review 0.1.685 B1 (`status-at-after.ts:44-58`): later pending beats otherKey
    name: "B1 (order): pending from queue or later row beats otherKey",
    side: daemonSide(),
    file: keyedFile({
      queued: true,
      pending: "queued",
      otherKey: { stored: STORED_KEY, asked: KEY },
    }),
    state: { state: "pending", key: KEY, phase: "queued" },
    status: { state: "no result", key: KEY, pending: "queued" },
    proof: unknownProof("not run (budget)"),
  },
  {
    // Review 0.1.685 B1 (`status-at-after.ts:48-66`): otherKey beats projectSetup, kept and rowPending
    name: "B1 (order): otherKey beats projectSetup, kept summary and early rowPending",
    side: daemonSide(),
    file: keyedFile({
      queued: true,
      otherKey: { stored: STORED_KEY, asked: KEY },
      projectSetup: { group: "tests", text: "db down" },
      kept: { kind: "summary", summary: "worker exited 1" },
      rowPending: "running",
    }),
    state: {
      state: "not determined",
      why: { kind: "other key", stored: STORED_KEY, asked: KEY },
    },
    status: { state: "not determined", reason: OTHER_KEY_REASON },
    proof: unknownProof(OTHER_KEY_REASON),
  },
  {
    // Review 0.1.685 B1 pin (f) (`status-at-after.ts:59-61`, `status-at-commit-rows.ts:140-143`): projectSetup beats early rowPending
    name: "B1 (f): projectSetup beats early rowPending when later row is not pending",
    side: daemonSide(),
    file: keyedFile({
      queued: true,
      projectSetup: { group: "tests", text: "db down" },
      rowPending: "running",
    }),
    state: { state: "not run", why: { kind: "setup", text: "db down", group: "tests" } },
    status: { state: "not run", reason: "setup", setup: "tests: db down" },
    proof: unknownProof("tests: db down"),
  },
  {
    // Review 0.1.685 B1 pin (g) (`status-at-after.ts:62-66`, `status-at-commit-rows.ts:140-143`): kept summary beats early rowPending
    name: "B1 (g): kept unknown summary beats early rowPending when later row is not pending",
    side: daemonSide(),
    file: keyedFile({
      queued: true,
      kept: { kind: "summary", summary: "worker exited 1" },
      rowPending: "running",
    }),
    state: {
      state: "not determined",
      why: { kind: "kept", why: { kind: "summary", summary: "worker exited 1" } },
    },
    status: { state: "not determined", reason: "its run kept no result: worker exited 1" },
    proof: unknownProof("its commit daemon kept no result for it"),
  },
  {
    // Review 0.1.685 B1 pin (h) (`status-at-commit-rows.ts:142-145`): early rowPending beats not selected for unqueued file
    name: "B1 (h): early rowPending beats not selected for an unqueued file",
    side: daemonSide({ selection: true }),
    file: keyedFile({
      queued: false,
      rowPending: "running",
      closure: "unchecked",
    }),
    state: { state: "pending", key: KEY, phase: "running" },
    status: { state: "no result", key: KEY, pending: "running" },
    proof: unknownProof("not run (budget)"),
  },
  {
    // Review 0.1.685 B1 (`status-at-commit-rows.ts:142-143`): early rowPending answers when no later reason applies
    name: "B1 (rowPending): early rowPending applies for queued file when later reasons are absent",
    side: daemonSide(),
    file: keyedFile({
      queued: true,
      rowPending: "queued",
    }),
    state: { state: "pending", key: KEY, phase: "queued" },
    status: { state: "no result", key: KEY, pending: "queued" },
    proof: unknownProof("not run (budget)"),
  },
];

runTable("commit-side decide: row-snapshot facts (otherKey, rowPending) and order", rows);
