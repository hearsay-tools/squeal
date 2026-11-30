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

const PASS_STATUS = {
  state: "pass" as const,
  key: KEY,
  origin: { kind: "commit" as const, worktreeId: COMMIT_WT, commit: COMMIT },
};
const PASS_PROOF = {
  end: { end: "pass" as const },
  from: "store" as const,
  stored: true,
  notStored: null,
  runs: 0,
};
const STORED_PASS = keyedFile({ records: [{ record: PASS_COMMIT, byTree: true }] });
const STORED_STATE = {
  state: "result" as const,
  key: KEY,
  records: [PASS_COMMIT],
  byTree: true,
  ranHere: false,
};
const UNKEYED_FILE = { listing: { kind: "unkeyed" as const, at: "read" as const } };
const UNKEYED_STATE = {
  state: "not determined" as const,
  why: { kind: "unkeyed" as const, at: "read" as const },
};

const rows: readonly Row[] = [
  // --- setupCovers: "files with no row" (default; status --at, status-at-commit-rows.ts:130-138,172-192) ---
  {
    // B1 / F1: status-at-commit-rows.ts:130-138 (keyed row survives failed setup)
    name: "B1 (files with no row): keyed file with stored pass under setup failed reads its result",
    side: daemonSide({
      setupCovers: "files with no row",
      setup: { phase: "failed", text: "pnpm install exited 1" },
    }),
    file: STORED_PASS,
    state: STORED_STATE,
    status: PASS_STATUS,
    proof: PASS_PROOF,
  },
  {
    // B1 / F1: status-at-commit-rows.ts:130-138 (keyed row survives unreached setup)
    name: "B1 (files with no row): keyed file with stored pass under setup unreached reads its result",
    side: daemonSide({
      setupCovers: "files with no row",
      setup: { phase: "unreached", why: { kind: "problem", text: "max commit daemons reached" } },
    }),
    file: STORED_PASS,
    state: STORED_STATE,
    status: PASS_STATUS,
    proof: PASS_PROOF,
  },
  {
    // B1 / F1: status-at-commit-rows.ts:130-138 (keyed row survives installing setup)
    name: "B1 (files with no row): keyed file with stored pass under setup installing reads its result",
    side: daemonSide({ setupCovers: "files with no row", setup: { phase: "installing" } }),
    file: STORED_PASS,
    state: STORED_STATE,
    status: PASS_STATUS,
    proof: PASS_PROOF,
  },
  {
    // B1 / F1: status-at-commit-rows.ts:132-133 (unkeyed row survives failed setup)
    name: "B1 (files with no row): unkeyed row under setup failed still reads unkeyed",
    side: daemonSide({
      setupCovers: "files with no row",
      setup: { phase: "failed", text: "pnpm install exited 1" },
    }),
    file: UNKEYED_FILE,
    state: UNKEYED_STATE,
    status: { state: "not determined", reason: "its commit daemon could not key it" },
    proof: unknownProof("its commit daemon could not key it"),
  },
  {
    // B1: status-at-commit-rows.ts:132-133 (unkeyed row survives unreached setup)
    name: "B1 (files with no row): unkeyed row under setup unreached still reads unkeyed",
    side: daemonSide({
      setupCovers: "files with no row",
      setup: { phase: "unreached", why: { kind: "none" } },
    }),
    file: UNKEYED_FILE,
    state: UNKEYED_STATE,
    status: { state: "not determined", reason: "its commit daemon could not key it" },
    proof: unknownProof("its commit daemon could not key it"),
  },
  {
    // B1: status-at-commit-rows.ts:132-133 (unkeyed row survives installing setup)
    name: "B1 (files with no row): unkeyed row under setup installing still reads unkeyed",
    side: daemonSide({ setupCovers: "files with no row", setup: { phase: "installing" } }),
    file: UNKEYED_FILE,
    state: UNKEYED_STATE,
    status: { state: "not determined", reason: "its commit daemon could not key it" },
    proof: unknownProof("its commit daemon could not key it"),
  },
  {
    // B1: status-at-commit-rows.ts:186 (unlisted file reads failed setup)
    name: "B1 (files with no row): unlisted file under setup failed reads setup failed",
    side: daemonSide({
      setupCovers: "files with no row",
      setup: { phase: "failed", text: "pnpm install exited 1" },
    }),
    file: unlistedFile(),
    state: { state: "not run", why: { kind: "setup", text: "pnpm install exited 1" } },
    status: { state: "not run", reason: "setup", setup: "pnpm install exited 1" },
    proof: unknownProof(`the commit daemon's setup at ${AT} failed: pnpm install exited 1`),
  },
  {
    // B1: status-at-commit-rows.ts:184 (unlisted file reads unreached setup)
    name: "B1 (files with no row): unlisted file under setup unreached reads unreached",
    side: daemonSide({
      setupCovers: "files with no row",
      setup: { phase: "unreached", why: { kind: "problem", text: "max commit daemons reached" } },
    }),
    file: unlistedFile(),
    state: {
      state: "not determined",
      why: { kind: "unreached", why: { kind: "problem", text: "max commit daemons reached" } },
    },
    status: { state: "not determined", reason: "max commit daemons reached" },
    proof: unknownProof("max commit daemons reached"),
  },
  {
    // B1: status-at-commit-rows.ts:187 (unlisted file reads installing setup)
    name: "B1 (files with no row): unlisted file under setup installing reads setting up",
    side: daemonSide({ setupCovers: "files with no row", setup: { phase: "installing" } }),
    file: unlistedFile(),
    state: { state: "pending", key: "", phase: "setting up" },
    status: { state: "no result", key: "", pending: "setting up" },
    proof: unknownProof("not run (budget)"),
  },

  // --- setupCovers: "every file" (proof, proof-green.ts:131-133,248-269) ---
  {
    // B1: proof-green.ts:131-133,264 (failed setup covers keyed row with stored pass)
    name: "B1 (every file): keyed file with stored pass under setup failed reads setup failed",
    side: daemonSide({
      setupCovers: "every file",
      setup: { phase: "failed", text: "pnpm install exited 1" },
    }),
    file: STORED_PASS,
    state: { state: "not run", why: { kind: "setup", text: "pnpm install exited 1" } },
    status: { state: "not run", reason: "setup", setup: "pnpm install exited 1" },
    proof: unknownProof(`the commit daemon's setup at ${AT} failed: pnpm install exited 1`),
  },
  {
    // B1: proof-green.ts:131-133,255 (unreached setup covers keyed row with stored pass)
    name: "B1 (every file): keyed file with stored pass under setup unreached reads unreached",
    side: daemonSide({
      setupCovers: "every file",
      setup: { phase: "unreached", why: { kind: "problem", text: "max commit daemons reached" } },
    }),
    file: STORED_PASS,
    state: {
      state: "not determined",
      why: { kind: "unreached", why: { kind: "problem", text: "max commit daemons reached" } },
    },
    status: { state: "not determined", reason: "max commit daemons reached" },
    proof: unknownProof("max commit daemons reached"),
  },
  {
    // B1: proof-green.ts:131-133,266 (installing setup covers keyed row with stored pass)
    name: "B1 (every file): keyed file with stored pass under setup installing reads setting up",
    side: daemonSide({ setupCovers: "every file", setup: { phase: "installing" } }),
    file: STORED_PASS,
    state: { state: "pending", key: "", phase: "setting up" },
    status: { state: "no result", key: "", pending: "setting up" },
    proof: unknownProof("not run (budget)"),
  },
  {
    // B1: proof-green.ts:131-133,264 (failed setup covers unkeyed row)
    name: "B1 (every file): unkeyed row under setup failed reads setup failed",
    side: daemonSide({
      setupCovers: "every file",
      setup: { phase: "failed", text: "pnpm install exited 1" },
    }),
    file: UNKEYED_FILE,
    state: { state: "not run", why: { kind: "setup", text: "pnpm install exited 1" } },
    status: { state: "not run", reason: "setup", setup: "pnpm install exited 1" },
    proof: unknownProof(`the commit daemon's setup at ${AT} failed: pnpm install exited 1`),
  },
  {
    // B1: proof-green.ts:131-133,255 (unreached setup covers unkeyed row)
    name: "B1 (every file): unkeyed row under setup unreached reads unreached",
    side: daemonSide({
      setupCovers: "every file",
      setup: { phase: "unreached", why: { kind: "problem", text: "max commit daemons reached" } },
    }),
    file: UNKEYED_FILE,
    state: {
      state: "not determined",
      why: { kind: "unreached", why: { kind: "problem", text: "max commit daemons reached" } },
    },
    status: { state: "not determined", reason: "max commit daemons reached" },
    proof: unknownProof("max commit daemons reached"),
  },
  {
    // B1: proof-green.ts:131-133,266 (installing setup covers unkeyed row)
    name: "B1 (every file): unkeyed row under setup installing reads setting up",
    side: daemonSide({ setupCovers: "every file", setup: { phase: "installing" } }),
    file: UNKEYED_FILE,
    state: { state: "pending", key: "", phase: "setting up" },
    status: { state: "no result", key: "", pending: "setting up" },
    proof: unknownProof("not run (budget)"),
  },
  {
    // B1: proof-green.ts:131-133,264 (failed setup covers unlisted file and beats daemonRefused)
    name: "B1 (every file): unlisted file under setup failed beats daemonRefused",
    side: daemonSide({
      setupCovers: "every file",
      setup: { phase: "failed", text: "pnpm install exited 1" },
    }),
    file: unlistedFile({ daemonRefused: "needs dist/gen.js" }),
    state: { state: "not run", why: { kind: "setup", text: "pnpm install exited 1" } },
    status: { state: "not run", reason: "setup", setup: "pnpm install exited 1" },
    proof: unknownProof(`the commit daemon's setup at ${AT} failed: pnpm install exited 1`),
  },
  {
    // B1: proof-green.ts:131-133,255 (unreached setup covers unlisted file)
    name: "B1 (every file): unlisted file under setup unreached reads unreached",
    side: daemonSide({
      setupCovers: "every file",
      setup: { phase: "unreached", why: { kind: "problem", text: "max commit daemons reached" } },
    }),
    file: unlistedFile(),
    state: {
      state: "not determined",
      why: { kind: "unreached", why: { kind: "problem", text: "max commit daemons reached" } },
    },
    status: { state: "not determined", reason: "max commit daemons reached" },
    proof: unknownProof("max commit daemons reached"),
  },
  {
    // B1: proof-green.ts:131-133,266 (installing setup covers unlisted file)
    name: "B1 (every file): unlisted file under setup installing reads setting up",
    side: daemonSide({ setupCovers: "every file", setup: { phase: "installing" } }),
    file: unlistedFile(),
    state: { state: "pending", key: "", phase: "setting up" },
    status: { state: "no result", key: "", pending: "setting up" },
    proof: unknownProof("not run (budget)"),
  },
];

runTable("commit-side decide: setup scope (B1)", rows);
