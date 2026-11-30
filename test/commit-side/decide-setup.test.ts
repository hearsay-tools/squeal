import {
  AT,
  COMMIT,
  COMMIT_WT,
  daemonSide,
  KEY,
  keyedFile,
  PASS_COMMIT,
  type Row,
  runTable,
  unknownProof,
  unlistedFile,
} from "./helpers.js";

const rows: readonly Row[] = [
  {
    // W4: status-at-commit-rows.ts:186; proof-green.ts:264
    name: "W4: daemon setup failed",
    side: daemonSide({ setup: { phase: "failed", text: "pnpm install exited 1" } }),
    file: {},
    state: { state: "not run", why: { kind: "setup", text: "pnpm install exited 1" } },
    status: { state: "not run", reason: "setup", setup: "pnpm install exited 1" },
    proof: unknownProof(`the commit daemon's setup at ${AT} failed: pnpm install exited 1`),
  },
  {
    // W5: status-at-commit-rows.ts:127; proof-green.ts:265
    name: "W5: daemon tree changed",
    side: daemonSide({
      setup: { phase: "changed", changed: { path: "package-lock.json", by: "install" } },
    }),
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
    side: daemonSide({ setup: { phase: "installing" } }),
    file: {},
    state: { state: "pending", key: "", phase: "setting up" },
    status: { state: "no result", key: "", pending: "setting up" },
    proof: unknownProof("not run (budget)"),
  },
  {
    // W7 (none): status-at-commit-rows.ts:184
    name: "W7: no commit daemon serves commit",
    side: daemonSide({ setup: { phase: "unreached", why: { kind: "none" } } }),
    file: {},
    state: { state: "not determined", why: { kind: "unreached", why: { kind: "none" } } },
    status: { state: "not determined", reason: `no commit daemon serves ${AT}` },
    proof: unknownProof(`no commit daemon serves ${AT}`),
  },
  {
    // W7 (problem, not late): status-at-commit-rows.ts:184; proof-green.ts:255
    name: "W7: commit daemon problem before budget",
    side: daemonSide({
      setup: { phase: "unreached", why: { kind: "problem", text: "max commit daemons reached" } },
    }),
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
    side: daemonSide({
      setup: {
        phase: "unreached",
        why: { kind: "problem", text: "did not answer in 60 s", late: true },
      },
    }),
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
    side: daemonSide({
      setup: { phase: "unreached", why: { kind: "read failed", detail: "socket closed" } },
    }),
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
    side: daemonSide({
      setup: { phase: "unreached", why: { kind: "tree read failed", detail: "git failed" } },
    }),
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
    side: daemonSide({ setup: { phase: "unreached", why: { kind: "budget" } } }),
    file: {},
    state: { state: "not determined", why: { kind: "unreached", why: { kind: "budget" } } },
    status: { state: "not determined", reason: `no commit daemon serves ${AT}` },
    proof: unknownProof("not run (budget)"),
  },
  {
    // F1: status-at-commit-rows.ts:130-138 (keyed row survives unreached setup)
    name: "F1: keyed file with stored result under setup unreached reads its result",
    side: daemonSide({ setup: { phase: "unreached", why: { kind: "none" } } }),
    file: keyedFile({ records: [{ record: PASS_COMMIT, byTree: true }] }),
    state: { state: "result", key: KEY, records: [PASS_COMMIT], byTree: true, ranHere: false },
    status: {
      state: "pass",
      key: KEY,
      origin: { kind: "commit", worktreeId: COMMIT_WT, commit: COMMIT },
    },
    proof: { end: { end: "pass" }, from: "store", stored: true, notStored: null, runs: 0 },
  },
  {
    // F1: status-at-commit-rows.ts:130-138 (keyed row survives failed setup)
    name: "F1: keyed file with stored result under setup failed reads its result",
    side: daemonSide({ setup: { phase: "failed", text: "pnpm install exited 1" } }),
    file: keyedFile({ records: [{ record: PASS_COMMIT, byTree: true }] }),
    state: { state: "result", key: KEY, records: [PASS_COMMIT], byTree: true, ranHere: false },
    status: {
      state: "pass",
      key: KEY,
      origin: { kind: "commit", worktreeId: COMMIT_WT, commit: COMMIT },
    },
    proof: { end: { end: "pass" }, from: "store", stored: true, notStored: null, runs: 0 },
  },
  {
    // F1: status-at-commit-rows.ts:130-138 (keyed row survives installing setup)
    name: "F1: keyed file with stored result under setup installing reads its result",
    side: daemonSide({ setup: { phase: "installing" } }),
    file: keyedFile({ records: [{ record: PASS_COMMIT, byTree: true }] }),
    state: { state: "result", key: KEY, records: [PASS_COMMIT], byTree: true, ranHere: false },
    status: {
      state: "pass",
      key: KEY,
      origin: { kind: "commit", worktreeId: COMMIT_WT, commit: COMMIT },
    },
    proof: { end: { end: "pass" }, from: "store", stored: true, notStored: null, runs: 0 },
  },
  {
    // F1: status-at-commit-rows.ts:132-133 (unkeyed row survives failed setup)
    name: "F1: unkeyed row under setup failed still reads unkeyed",
    side: daemonSide({ setup: { phase: "failed", text: "pnpm install exited 1" } }),
    file: { listing: { kind: "unkeyed", at: "read" } },
    state: { state: "not determined", why: { kind: "unkeyed", at: "read" } },
    status: { state: "not determined", reason: "its commit daemon could not key it" },
    proof: unknownProof("its commit daemon could not key it"),
  },
  {
    // F1: status-at-commit-rows.ts:186,188 (setup failed beats absent for unlisted file)
    name: "F1: unlisted file absent from commit under setup failed reads setup failed before absent",
    side: daemonSide({ setup: { phase: "failed", text: "pnpm install exited 1" } }),
    file: unlistedFile({ inCommit: false }),
    state: { state: "not run", why: { kind: "setup", text: "pnpm install exited 1" } },
    status: { state: "not run", reason: "setup", setup: "pnpm install exited 1" },
    proof: unknownProof(`the commit daemon's setup at ${AT} failed: pnpm install exited 1`),
  },
  {
    // F2: status-at-commit-rows.ts:128-131; proof-green-run.ts:143-144 (refusal beats missing row)
    name: "F2: daemon-refused file whose row is gone reads the refusal text",
    side: daemonSide(),
    file: unlistedFile({
      listing: { kind: "unlisted", wasListed: true },
      daemonRefused: `it needs dist/gen.js, which git does not hold at ${AT}`,
    }),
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
  {
    // F2: status-at-commit-rows.ts:128-133; proof-green-run.ts:143-145 (refusal beats null key)
    name: "F2: daemon-refused file whose key is null reads the refusal text",
    side: daemonSide(),
    file: {
      listing: { kind: "unkeyed", at: "read" },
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
];

runTable("commit-side decide: setup", rows);
