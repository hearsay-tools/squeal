import {
  AT,
  daemonSide,
  keyedFile,
  PASS_COMMIT,
  type Row,
  runTable,
  unknownProof,
  unlistedFile,
} from "./helpers.js";

const STORED = [{ record: PASS_COMMIT, byTree: true }] as const;
const GONE_ROW = unlistedFile({ listing: { kind: "unlisted", wasListed: true } });
const NULL_KEY = { listing: { kind: "unkeyed" as const, at: "read" as const } };

const REFUSED = { why: "refused" as const, text: "busy" };
const REFUSED_STATE = {
  state: "not determined" as const,
  why: { kind: "ask" as const, ...REFUSED },
};
const REFUSED_STATUS = { state: "not determined" as const, reason: "busy" };
const REFUSED_PROOF = unknownProof(`its commit daemon at ${AT} took no run: busy`);

const FAILED_NONE = { why: "failed" as const, text: null };
const FAILED_NONE_STATE = {
  state: "not determined" as const,
  why: { kind: "ask" as const, ...FAILED_NONE },
};
const FAILED_NONE_STATUS = { state: "not determined" as const, reason: "the ask failed" };
const FAILED_NONE_PROOF = unknownProof("the commit daemon's ask failed");

const NOT_KEPT_NONE = { why: "not kept" as const, text: null };
const NOT_KEPT_NONE_STATE = {
  state: "not determined" as const,
  why: { kind: "ask" as const, ...NOT_KEPT_NONE },
};
const NOT_KEPT_NONE_STATUS = {
  state: "not determined" as const,
  reason: `its commit daemon at ${AT} kept no ask`,
};
const NOT_KEPT_NONE_PROOF = unknownProof(`its commit daemon at ${AT} kept no ask`);

const BUDGET_STATE = { state: "not run" as const, why: { kind: "budget" as const } };
const BUDGET_STATUS = { state: "not run" as const, reason: "budget" as const };
const BUDGET_PROOF = unknownProof("not run (budget)");

const rows: readonly Row[] = [
  // --- Terminal refused ask (W22 / B2: proof-green-run.ts:62,81-83) ---
  {
    name: "W22 / B2: terminal refused ask beats stored pass at key",
    side: daemonSide(),
    file: keyedFile({ terminalAsk: REFUSED, records: STORED }),
    state: REFUSED_STATE,
    status: REFUSED_STATUS,
    proof: REFUSED_PROOF,
  },
  {
    name: "W22 / B2: terminal refused ask beats missing row",
    side: daemonSide(),
    file: { ...GONE_ROW, terminalAsk: REFUSED },
    state: REFUSED_STATE,
    status: REFUSED_STATUS,
    proof: REFUSED_PROOF,
  },
  {
    name: "W22 / B2: terminal refused ask beats null key",
    side: daemonSide(),
    file: { ...NULL_KEY, terminalAsk: REFUSED },
    state: REFUSED_STATE,
    status: REFUSED_STATUS,
    proof: REFUSED_PROOF,
  },

  // --- Terminal failed ask (W22 / B2: proof-green-run.ts:68,81-83) ---
  {
    name: "W22 / B2: terminal failed ask (no text) beats stored pass at key",
    side: daemonSide(),
    file: keyedFile({ terminalAsk: FAILED_NONE, records: STORED }),
    state: FAILED_NONE_STATE,
    status: FAILED_NONE_STATUS,
    proof: FAILED_NONE_PROOF,
  },
  {
    name: "W22 / B2: terminal failed ask (no text) beats missing row",
    side: daemonSide(),
    file: { ...GONE_ROW, terminalAsk: FAILED_NONE },
    state: FAILED_NONE_STATE,
    status: FAILED_NONE_STATUS,
    proof: FAILED_NONE_PROOF,
  },
  {
    name: "W22 / B2: terminal failed ask (no text) beats null key",
    side: daemonSide(),
    file: { ...NULL_KEY, terminalAsk: FAILED_NONE },
    state: FAILED_NONE_STATE,
    status: FAILED_NONE_STATUS,
    proof: FAILED_NONE_PROOF,
  },
  {
    name: "W22 / B2: terminal failed ask (with text) beats stored pass at key",
    side: daemonSide(),
    file: keyedFile({
      terminalAsk: { why: "failed", text: "runner crashed" },
      records: STORED,
    }),
    state: {
      state: "not determined",
      why: { kind: "ask", why: "failed", text: "runner crashed" },
    },
    status: { state: "not determined", reason: "runner crashed" },
    proof: unknownProof("runner crashed"),
  },

  // --- Terminal not-kept ask (W22 / B2: proof-green-run.ts:66,81-83) ---
  {
    name: "W22 / B2: terminal not-kept ask (no text) beats stored pass at key",
    side: daemonSide(),
    file: keyedFile({ terminalAsk: NOT_KEPT_NONE, records: STORED }),
    state: NOT_KEPT_NONE_STATE,
    status: NOT_KEPT_NONE_STATUS,
    proof: NOT_KEPT_NONE_PROOF,
  },
  {
    name: "W22 / B2: terminal not-kept ask (no text) beats missing row",
    side: daemonSide(),
    file: { ...GONE_ROW, terminalAsk: NOT_KEPT_NONE },
    state: NOT_KEPT_NONE_STATE,
    status: NOT_KEPT_NONE_STATUS,
    proof: NOT_KEPT_NONE_PROOF,
  },
  {
    name: "W22 / B2: terminal not-kept ask (no text) beats null key",
    side: daemonSide(),
    file: { ...NULL_KEY, terminalAsk: NOT_KEPT_NONE },
    state: NOT_KEPT_NONE_STATE,
    status: NOT_KEPT_NONE_STATUS,
    proof: NOT_KEPT_NONE_PROOF,
  },
  {
    name: "W22 / B2: terminal not-kept ask (with read problem) beats stored pass at key",
    side: daemonSide(),
    file: keyedFile({
      terminalAsk: { why: "not kept", text: "socket closed" },
      records: STORED,
    }),
    state: {
      state: "not determined",
      why: { kind: "ask", why: "not kept", text: "socket closed" },
    },
    status: { state: "not determined", reason: "socket closed" },
    proof: unknownProof("socket closed"),
  },

  // --- Terminal pre-ask budget (B2: proof-green-run.ts:57,81-83) ---
  {
    name: "B2: pre-ask budget beats stored pass at key",
    side: daemonSide(),
    file: keyedFile({ terminalBudget: true, records: STORED }),
    state: BUDGET_STATE,
    status: BUDGET_STATUS,
    proof: BUDGET_PROOF,
  },
  {
    name: "B2: pre-ask budget beats missing row",
    side: daemonSide(),
    file: { ...GONE_ROW, terminalBudget: true },
    state: BUDGET_STATE,
    status: BUDGET_STATUS,
    proof: BUDGET_PROOF,
  },
  {
    name: "B2: pre-ask budget beats null key",
    side: daemonSide(),
    file: { ...NULL_KEY, terminalBudget: true },
    state: BUDGET_STATE,
    status: BUDGET_STATUS,
    proof: BUDGET_PROOF,
  },

  // --- Order relative to daemonRefused and setup ---
  {
    name: "B2: terminal ask beats daemonRefused",
    side: daemonSide(),
    file: keyedFile({ terminalAsk: REFUSED, daemonRefused: "needs dist/gen.js" }),
    state: REFUSED_STATE,
    status: REFUSED_STATUS,
    proof: REFUSED_PROOF,
  },
  {
    name: "B2: every-file setup failure beats terminal ask",
    side: daemonSide({
      setupCovers: "every file",
      setup: { phase: "failed", text: "pnpm install exited 1" },
    }),
    file: keyedFile({ terminalAsk: REFUSED, records: STORED }),
    state: { state: "not run", why: { kind: "setup", text: "pnpm install exited 1" } },
    status: { state: "not run", reason: "setup", setup: "pnpm install exited 1" },
    proof: unknownProof(`the commit daemon's setup at ${AT} failed: pnpm install exited 1`),
  },
];

runTable("commit-side decide: terminal ask and pre-ask budget (B2)", rows);
