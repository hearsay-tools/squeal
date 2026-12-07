import { mkdtempSync, rmSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterAll, beforeAll, beforeEach, describe, expect, it } from "vitest";
import { requestDaemon } from "../../src/core/daemon/client.js";
import { type DeskEvents, type FrontDesk, prepareFrontDesk } from "../../src/core/daemon/desk.js";
import type { DeskIdentity } from "../../src/core/daemon/desk-messages.js";
import { NO_EXEC, PORT_METHODS, type PortMethod } from "../../src/core/daemon/requests-port.js";
import {
  GROUP_NOT_SUPPORTED,
  type GroupRequested,
  type Held,
  NARROW_NOT_SUPPORTED,
} from "../../src/core/daemon/run-group.js";
import type { CommitAskRequest } from "../../src/core/types/commit-ask.js";
import {
  type AbsolutePath,
  type EpochMs,
  PAYLOAD_SCHEMA_VERSION,
  type RelativePath,
  type RevisionNumber,
  type WorktreeId,
} from "../../src/core/types/common.js";
import type {
  DaemonRequest,
  DaemonResponse,
  ExecBeginOutcome,
  ExecEndOutcome,
  RemoteSleepOutcome,
  SyncAnswer,
} from "../../src/core/types/daemon.js";
import type {
  ImportOutcome,
  ImportRequest,
  KeepOutcome,
  KeepRequest,
  SentBatch,
} from "../../src/core/types/daemon-writes.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { FullSuiteCheckpoint, NarrowRun } from "../../src/core/types/scheduler.js";

/*
 * Row 011-453 (card 6, wave 1): pins every daemon request type over both
 * transports (in-worker and in-thread) before the request bridge refactor.
 * Where the transports differ today, each transport asserts its own answer
 * and names the drift in a comment.
 */

const S = PAYLOAD_SCHEMA_VERSION;
const WORKTREE = "0123456789abcdef" as WorktreeId;
const SCHEMA = 7;
const VERSION = "0.1.0";
const INCARNATION = `${VERSION}@1#t`;
const NOT_RUNNING = "the daemon is not running a scheduler";
const FILE_A: TestFileRef = { project: "", path: "test/a.test.ts" };
const BATCH: SentBatch = { sqls: ["INSERT INTO t VALUES (?)"], rows: [[0, "v"]] };

const CHECKPOINT: FullSuiteCheckpoint = {
  id: "cp-1",
  worktreeId: WORKTREE,
  revision: 2 as RevisionNumber,
  kind: "run-all",
  testFiles: [FILE_A],
  startedAt: 10 as EpochMs,
  completedAt: null,
  end: null,
  lane: "fast",
  owner: "cp-owner",
  coveredId: "cov-all",
};
const { owner: CP_OWNER, coveredId: CP_COVERED, ...CP_RECORD } = CHECKPOINT;

const NARROW: NarrowRun = {
  selected: [FILE_A],
  reached: 1,
  others: [],
  unmatched: [],
  current: 0,
  notRun: [],
  promoted: 1,
};

const SYNC_ANSWER: SyncAnswer = {
  revision: 7 as RevisionNumber,
  readers: { "src/a.ts": [FILE_A] },
};
const SLEEP_OUTCOME: RemoteSleepOutcome = { kind: "slept", provider: "fly", machine: "m1" };
const EXEC_BEGIN_OUTCOME: ExecBeginOutcome = { placement: "local", reason: "no remote pool" };
const EXEC_END_OUTCOME: ExecEndOutcome = { kind: "swept", deleted: 2 };
const IMPORT_OUTCOME: ImportOutcome = {
  counts: { results: 1, alreadyStored: 0, closures: 0, observed: 0, startup: 0, rekeyed: 0 },
  commitHere: true,
};
const KEEP_OUTCOME: KeepOutcome = { kept: true };

const WRITE_REQ: DaemonRequest = {
  type: "write",
  worktreeId: WORKTREE,
  storeSchema: SCHEMA,
  token: null,
  release: false,
  batch: BATCH,
};
const IMPORT_REQ: ImportRequest = {
  type: "import",
  worktreeId: WORKTREE,
  storeSchema: SCHEMA,
  file: "/tmp/export.json",
  fileHash: "a".repeat(64),
  dryRun: false,
};
const keepReq = (id: string): KeepRequest => ({
  type: "keep",
  id,
  worktreeId: WORKTREE,
  storeSchema: SCHEMA,
  write: {
    kind: "seen",
    seen: [{ ref: FILE_A, add: ["src/a.ts" as RelativePath], direct: [], modules: [] }],
  },
});
const COMMIT_ASK_REQ: CommitAskRequest = {
  type: "commit-ask",
  owner: "ask-1",
  changed: ["src/a.ts" as RelativePath],
  named: ["test/a.test.ts" as RelativePath],
  allMissing: false,
};

interface AskRow {
  readonly name: string;
  readonly request: (tag: string) => DaemonRequest;
  readonly status: (requestId: string) => DaemonRequest;
  readonly settled: (r: DaemonResponse) => boolean;
  readonly answered: (requestId: string) => Record<string, unknown>;
  readonly expectedCall: { readonly method: PortMethod; readonly args: unknown[] };
  readonly failed: (requestId: string, worker: boolean) => Record<string, unknown>;
  readonly missing:
    | null
    | {
        readonly immediateInThread: false;
        readonly settled: (requestId: string, worker: boolean) => Record<string, unknown>;
      }
    | {
        readonly immediateInThread: true;
        readonly inThreadError: string;
        readonly workerSettled: (requestId: string) => Record<string, unknown>;
      };
}

const ASK_ROWS: readonly AskRow[] = [
  {
    name: "run-all",
    request: () => ({ type: "run-all", force: true, observeIgnored: true, lane: "fast" }),
    status: (requestId) => ({ type: "run-all-status", requestId }),
    settled: (r) => r.ok && r.type === "run-all" && (r.checkpoint !== null || r.error !== null),
    answered: (requestId) => ({
      schemaVersion: S,
      ok: true,
      type: "run-all",
      requestId,
      checkpoint: CP_RECORD,
      owner: CP_OWNER,
      coveredId: CP_COVERED,
      error: null,
    }),
    expectedCall: {
      method: "requestFullSuite",
      args: [{ force: true, observeIgnored: true, lane: "fast" }],
    },
    // Row 011-457: both transports answer the error's message (before, the worker posted `String(error)`).
    failed: (requestId) => ({
      schemaVersion: S,
      ok: true,
      type: "run-all",
      requestId,
      checkpoint: null,
      error: NOT_RUNNING,
    }),
    missing: null,
  },
  {
    name: "run-slow",
    request: () => ({ type: "run-slow" }),
    status: (requestId) => ({ type: "run-slow-status", requestId }),
    settled: (r) => r.ok && r.type === "run-slow" && (r.requested !== null || r.error !== null),
    answered: (requestId) => ({
      schemaVersion: S,
      ok: true,
      type: "run-slow",
      requestId,
      requested: { revision: 3, queued: 2, coveredId: "cov-slow" },
      error: null,
    }),
    expectedCall: { method: "requestSlowSuite", args: [] },
    failed: (requestId) => ({
      schemaVersion: S,
      ok: true,
      type: "run-slow",
      requestId,
      requested: null,
      error: NOT_RUNNING,
    }),
    missing: null,
  },
  {
    name: "run-group",
    request: () => ({ type: "run-group", group: "lint" }),
    status: (requestId) => ({ type: "run-group-status", requestId }),
    settled: (r) =>
      r.ok && r.type === "run-group" && (r.requested !== null || r.unknown || r.error !== null),
    answered: (requestId) => ({
      schemaVersion: S,
      ok: true,
      type: "run-group",
      requestId,
      group: "lint",
      requested: { revision: 4, queued: 1, coveredId: "cov-group" },
      unknown: false,
      error: null,
      holder: null,
    }),
    expectedCall: { method: "requestGroup", args: ["lint", undefined, undefined] },
    failed: (requestId) => ({
      schemaVersion: S,
      ok: true,
      type: "run-group",
      requestId,
      group: "lint",
      requested: null,
      unknown: false,
      error: NOT_RUNNING,
      holder: null,
    }),
    missing: {
      immediateInThread: false,
      settled: (requestId) => ({
        schemaVersion: S,
        ok: true,
        type: "run-group",
        requestId,
        group: "lint",
        requested: null,
        unknown: false,
        error: GROUP_NOT_SUPPORTED,
        holder: null,
      }),
    },
  },
  {
    name: "run-group-paths",
    request: () => ({
      type: "run-group-paths",
      group: "slow",
      paths: ["src/a.ts" as RelativePath],
      at: true,
      lead: true,
    }),
    status: (requestId) => ({ type: "run-group-status", requestId }),
    settled: (r) =>
      r.ok && r.type === "run-group" && (r.requested !== null || r.unknown || r.error !== null),
    answered: (requestId) => ({
      schemaVersion: S,
      ok: true,
      type: "run-group",
      requestId,
      group: "slow",
      requested: { revision: 5, queued: 1 },
      unknown: false,
      error: null,
      holder: null,
      narrow: NARROW,
    }),
    expectedCall: {
      method: "requestGroup",
      args: ["slow", ["src/a.ts"], { lead: true, at: true }],
    },
    failed: (requestId) => ({
      schemaVersion: S,
      ok: true,
      type: "run-group",
      requestId,
      group: "slow",
      requested: null,
      unknown: false,
      error: NOT_RUNNING,
      holder: null,
    }),
    missing: {
      immediateInThread: false,
      // Transport difference: in-thread `groupRequests` (`run-group.ts:332`) rejects with `NARROW_NOT_SUPPORTED`
      // when `paths` is given; in-worker `front-desk.ts` always supplies `requestGroup` and `desk.ts:356`
      // rejects with `GROUP_NOT_SUPPORTED` regardless of `message.paths`.
      settled: (requestId, worker) => ({
        schemaVersion: S,
        ok: true,
        type: "run-group",
        requestId,
        group: "slow",
        requested: null,
        unknown: false,
        error: worker ? GROUP_NOT_SUPPORTED : NARROW_NOT_SUPPORTED,
        holder: null,
      }),
    },
  },
  {
    name: "sync",
    request: () => ({ type: "sync", paths: ["src/a.ts" as RelativePath], read: "snapshot" }),
    status: (requestId) => ({ type: "sync-status", requestId }),
    settled: (r) => r.ok && r.type === "sync" && (r.revision !== null || r.error !== null),
    answered: (requestId) => ({
      schemaVersion: S,
      ok: true,
      type: "sync",
      requestId,
      revision: 7,
      readers: SYNC_ANSWER.readers,
      error: null,
      moves: true,
      incarnation: INCARNATION,
    }),
    expectedCall: { method: "requestSync", args: [["src/a.ts"], "snapshot"] },
    failed: (requestId) => ({
      schemaVersion: S,
      ok: true,
      type: "sync",
      requestId,
      revision: null,
      error: NOT_RUNNING,
      moves: true,
      incarnation: INCARNATION,
    }),
    missing: null,
  },
  {
    name: "hold",
    request: () => ({ type: "hold" }),
    status: (requestId) => ({ type: "hold-status", requestId }),
    settled: (r) => r.ok && r.type === "hold" && r.settled,
    answered: (requestId) => ({
      schemaVersion: S,
      ok: true,
      type: "hold",
      requestId,
      settled: true,
      holding: true,
      error: null,
    }),
    expectedCall: { method: "requestHold", args: [] },
    failed: (requestId) => ({
      schemaVersion: S,
      ok: true,
      type: "hold",
      requestId,
      settled: true,
      holding: null,
      error: NOT_RUNNING,
    }),
    // Transport difference: in-thread refuses at once (`handlers.ts:453`); worker answers `ok: true`
    // and settles with `desk.ts:383`'s error on `hold-status`.
    missing: {
      immediateInThread: true,
      inThreadError: "this daemon cannot hold",
      workerSettled: (requestId) => ({
        schemaVersion: S,
        ok: true,
        type: "hold",
        requestId,
        settled: true,
        holding: null,
        error: "this daemon cannot hold",
      }),
    },
  },
  ...(["exec-begin", "exec-end"] as const).map((type) => {
    const outcome = type === "exec-begin" ? EXEC_BEGIN_OUTCOME : EXEC_END_OUTCOME;
    const method = type === "exec-begin" ? "requestExecBegin" : "requestExecEnd";
    const state = (requestId: string, out: unknown, error: string | null) =>
      ({
        schemaVersion: S,
        ok: true,
        type,
        requestId,
        settled: true,
        outcome: out,
        error,
      }) as Record<string, unknown>;
    return {
      name: type,
      request: () => ({ type, token: "hold-7" }),
      status: (requestId: string) => ({ type: `${type}-status` as const, requestId }),
      settled: (r: DaemonResponse) => r.ok && r.type === type && r.settled,
      answered: (requestId: string) => state(requestId, outcome, null),
      expectedCall: { method, args: ["hold-7"] },
      failed: (requestId: string) => state(requestId, null, NOT_RUNNING),
      missing: {
        immediateInThread: true,
        inThreadError: NO_EXEC,
        workerSettled: (requestId: string) => state(requestId, null, NO_EXEC),
      },
    } as AskRow;
  }),
  {
    name: "remote-sleep",
    request: () => ({ type: "remote-sleep" }),
    status: (requestId) => ({ type: "remote-sleep-status", requestId }),
    settled: (r) => r.ok && r.type === "remote-sleep" && r.settled,
    answered: (requestId) => ({
      schemaVersion: S,
      ok: true,
      type: "remote-sleep",
      requestId,
      settled: true,
      outcome: SLEEP_OUTCOME,
      error: null,
    }),
    expectedCall: { method: "requestRemoteSleep", args: [] },
    failed: (requestId) => ({
      schemaVersion: S,
      ok: true,
      type: "remote-sleep",
      requestId,
      settled: true,
      outcome: null,
      error: NOT_RUNNING,
    }),
    // Transport difference: in-thread refuses at once (`handlers.ts:474`); worker answers `ok: true`
    // and settles with `desk.ts:397`'s error on `remote-sleep-status`.
    missing: {
      immediateInThread: true,
      inThreadError: "this daemon has no remote lane to sleep",
      workerSettled: (requestId) => ({
        schemaVersion: S,
        ok: true,
        type: "remote-sleep",
        requestId,
        settled: true,
        outcome: null,
        error: "this daemon has no remote lane to sleep",
      }),
    },
  },
  {
    name: "write",
    request: () => WRITE_REQ,
    status: (requestId) => ({ type: "write-status", requestId }),
    settled: (r) => r.ok && r.type === "write" && r.written !== null,
    answered: (requestId) => ({
      schemaVersion: S,
      ok: true,
      type: "write",
      requestId,
      written: true,
      error: null,
    }),
    expectedCall: { method: "requestWrite", args: [BATCH] },
    failed: (requestId) => ({
      schemaVersion: S,
      ok: true,
      type: "write",
      requestId,
      written: false,
      error: NOT_RUNNING,
    }),
    // Transport difference: with `storeSchema` set and `requestWrite` absent, in-thread omits `WriteDesk`
    // (`desk.ts:518`) and refuses at once; worker (`front-desk.ts:154`) answers `ok: true` and settles with `NO_WRITES`.
    missing: {
      immediateInThread: true,
      inThreadError: "this daemon takes no writes",
      workerSettled: (requestId) => ({
        schemaVersion: S,
        ok: true,
        type: "write",
        requestId,
        written: false,
        error: "this daemon takes no writes",
      }),
    },
  },
  {
    name: "import",
    request: () => IMPORT_REQ,
    status: (requestId) => ({ type: "import-status", requestId }),
    settled: (r) => r.ok && r.type === "import" && r.outcome !== null,
    answered: (requestId) => ({
      schemaVersion: S,
      ok: true,
      type: "import",
      requestId,
      outcome: IMPORT_OUTCOME,
    }),
    expectedCall: { method: "requestImport", args: [IMPORT_REQ] },
    failed: (requestId) => ({
      schemaVersion: S,
      ok: true,
      type: "import",
      requestId,
      outcome: { failed: NOT_RUNNING },
    }),
    // Transport difference: with `storeSchema` set and `requestImport` absent, in-thread omits `imports`
    // (`desk.ts:521`) and refuses at once; worker (`front-desk.ts:154`) answers `ok: true` and settles with `NO_IMPORTS`.
    missing: {
      immediateInThread: true,
      inThreadError: "this daemon takes no imports",
      workerSettled: (requestId) => ({
        schemaVersion: S,
        ok: true,
        type: "import",
        requestId,
        outcome: { failed: "this daemon takes no imports" },
      }),
    },
  },
  {
    name: "keep",
    request: (tag) => keepReq(`keep-${tag}`),
    status: (requestId) => ({ type: "keep-status", requestId }),
    settled: (r) => r.ok && r.type === "keep" && r.outcome !== null,
    answered: (requestId) => ({
      schemaVersion: S,
      ok: true,
      type: "keep",
      requestId,
      outcome: KEEP_OUTCOME,
    }),
    expectedCall: { method: "requestKeep", args: [keepReq("keep-answered")] },
    failed: (requestId) => ({
      schemaVersion: S,
      ok: true,
      type: "keep",
      requestId,
      outcome: { failed: NOT_RUNNING },
    }),
    // Transport difference: with `storeSchema` set and `requestKeep` absent, in-thread omits `keeps`
    // (`desk.ts:524`) and refuses at once; worker (`front-desk.ts:154`) answers `ok: true` and settles with `NO_KEEPS`.
    missing: {
      immediateInThread: true,
      inThreadError: "this daemon takes no kept files",
      workerSettled: (requestId) => ({
        schemaVersion: S,
        ok: true,
        type: "keep",
        requestId,
        outcome: { failed: "this daemon takes no kept files" },
      }),
    },
  },
];

interface FireRow {
  readonly name: string;
  readonly request: DaemonRequest;
  readonly answer: Record<string, unknown>;
  readonly expectedCall: { readonly method: PortMethod; readonly args: unknown[] };
  readonly tell: boolean;
  readonly refusedWhenStopping: boolean;
  readonly missing: null | "same-ok" | { readonly inThreadError: string };
}

const FIRE_ROWS: readonly FireRow[] = [
  {
    name: "resume",
    request: { type: "resume" },
    answer: { schemaVersion: S, ok: true, type: "resume" },
    expectedCall: { method: "requestResume", args: [] },
    tell: false,
    refusedWhenStopping: false,
    // Transport difference: in-thread refuses (`handlers.ts:496`); worker answers `ok: true` (`front-desk.ts:130`).
    missing: { inThreadError: "this daemon cannot hold" },
  },
  {
    name: "retry",
    request: { type: "retry" },
    answer: { schemaVersion: S, ok: true, type: "retry" },
    expectedCall: { method: "requestRetries", args: [] },
    tell: false,
    refusedWhenStopping: false,
    missing: "same-ok",
  },
  {
    name: "promote",
    request: {
      type: "promote",
      testFiles: [FILE_A],
      withinMs: 5_000,
      wakeCatchUp: true,
      selected: 3,
    },
    answer: { schemaVersion: S, ok: true, type: "promote" },
    expectedCall: { method: "requestPromotion", args: [[FILE_A], 5_000, true, 3] },
    tell: false,
    refusedWhenStopping: false,
    // Transport difference: in-thread refuses (`handlers.ts:500`); worker answers `ok: true` (`front-desk.ts:140`).
    missing: { inThreadError: "this daemon cannot promote" },
  },
  {
    name: "focus",
    request: { type: "focus", testFiles: [FILE_A], texts: ["case 1"], withinMs: 5_000 },
    answer: { schemaVersion: S, ok: true, type: "focus" },
    expectedCall: { method: "requestFocus", args: [[FILE_A], ["case 1"], 5_000] },
    tell: false,
    refusedWhenStopping: false,
    // Transport difference: in-thread refuses (`handlers.ts:513`); worker answers `ok: true` (`front-desk.ts:148`).
    missing: { inThreadError: "this daemon cannot focus" },
  },
  {
    name: "nudge",
    request: { type: "nudge" },
    answer: { schemaVersion: S, ok: true, type: "nudge" },
    expectedCall: { method: "onNudge", args: [] },
    tell: true,
    refusedWhenStopping: false,
    missing: "same-ok",
  },
  {
    name: "commit-ask",
    request: COMMIT_ASK_REQ,
    answer: { schemaVersion: S, ok: true, type: "commit-ask", owner: COMMIT_ASK_REQ.owner },
    expectedCall: { method: "commitAsk", args: [COMMIT_ASK_REQ] },
    tell: true,
    refusedWhenStopping: true,
    // Transport difference: with `commit: true` and `commitAsk` absent, in-thread omits `CommitDesk`
    // (`desk.ts:486`) and refuses; worker (`front-desk.ts:77`) creates `CommitDesk` and answers `ok: true`.
    missing: { inThreadError: "this daemon serves no commit worktree" },
  },
  {
    name: "stop",
    request: { type: "stop" },
    answer: { schemaVersion: S, ok: true, type: "stop" },
    expectedCall: { method: "onStop", args: [] },
    tell: true,
    refusedWhenStopping: false,
    missing: null,
  },
  {
    name: "step-down",
    request: { type: "step-down", version: "9.9.9" },
    answer: {
      schemaVersion: S,
      ok: true,
      type: "step-down",
      squealVersion: VERSION,
      steppingDown: true,
    },
    expectedCall: { method: "onStepDown", args: ["9.9.9"] },
    tell: true,
    refusedWhenStopping: false,
    missing: null,
  },
];

interface OpenFixture {
  readonly socketPath: AbsolutePath;
  readonly desk: FrontDesk;
  close(): Promise<void>;
}

async function openDesk(
  worker: boolean,
  events: DeskEvents,
  extra: Partial<Pick<DeskIdentity, "storeSchema" | "commit">> = {},
): Promise<OpenFixture> {
  const dir = mkdtempSync("/tmp/sq-port-");
  const socketPath = join(dir, "d.sock") as AbsolutePath;
  const prepared = prepareFrontDesk(
    worker
      ? {
          script: fileURLToPath(new URL("../../src/core/daemon/front-desk.ts", import.meta.url)),
          execArgv: [
            "--disable-warning=ExperimentalWarning",
            "--import",
            fileURLToPath(new URL("../store/child/register-ts.mjs", import.meta.url)),
          ],
        }
      : null,
  );
  const desk = await prepared.open(
    {
      socketPath,
      worktreeId: WORKTREE,
      root: "/",
      squealVersion: VERSION,
      startedAt: 1 as EpochMs,
      token: "t",
      ...extra,
    },
    events,
  );
  return {
    socketPath,
    desk,
    async close() {
      await desk.close();
      rmSync(dir, { recursive: true, force: true });
    },
  };
}

function send(socketPath: AbsolutePath, request: DaemonRequest): Promise<DaemonResponse> {
  return requestDaemon(socketPath, request, 2_000);
}

async function setPhaseAndWait(fixture: OpenFixture, phase: "ready" | "stopping"): Promise<void> {
  fixture.desk.setPhase(phase);
  const until = Date.now() + 2_000;
  while (Date.now() < until) {
    const answer = await send(fixture.socketPath, { type: "ping" });
    if (answer.ok && answer.type === "ping" && answer.phase === phase) return;
    await new Promise((resolve) => setTimeout(resolve, 10));
  }
  throw new Error(`desk phase did not become ${phase}`);
}

async function pollStatus(
  socketPath: AbsolutePath,
  statusRequest: DaemonRequest,
  done: (r: DaemonResponse) => boolean,
): Promise<DaemonResponse> {
  let latest: DaemonResponse | undefined;
  await expect
    .poll(async () => {
      latest = await send(socketPath, statusRequest);
      return done(latest);
    })
    .toBe(true);
  if (latest === undefined) throw new Error("status never settled");
  return latest;
}

function requestIdOf(response: DaemonResponse): string {
  expect(response.ok).toBe(true);
  return (response as { readonly requestId: string }).requestId;
}

const TRANSPORTS = [
  { name: "in the worker thread", worker: true },
  { name: "on the main thread", worker: false },
] as const;

describe("PORT_METHODS", () => {
  it("covers every DaemonRequests member with its kind and missing text", () => {
    const methods = Object.keys(PORT_METHODS).sort();
    expect(methods).toEqual([
      "commitAsk",
      "onActivity",
      "onNudge",
      "onStepDown",
      "onStop",
      "requestExecBegin",
      "requestExecEnd",
      "requestFocus",
      "requestFullSuite",
      "requestGroup",
      "requestHold",
      "requestImport",
      "requestKeep",
      "requestPromotion",
      "requestRemoteSleep",
      "requestResume",
      "requestRetries",
      "requestSlowSuite",
      "requestSync",
      "requestWrite",
    ]);
    expect(PORT_METHODS.requestGroup.missing).toBe(GROUP_NOT_SUPPORTED);
    expect(PORT_METHODS.requestHold.missing).toBe("this daemon cannot hold");
    expect(PORT_METHODS.requestRemoteSleep.missing).toBe("this daemon has no remote lane to sleep");
    expect(PORT_METHODS.requestExecBegin.missing).toBe(NO_EXEC);
    expect(PORT_METHODS.requestExecEnd.missing).toBe(NO_EXEC);
    expect(PORT_METHODS.requestWrite.missing).toBe("this daemon takes no writes");
    expect(PORT_METHODS.requestImport.missing).toBe("this daemon takes no imports");
    expect(PORT_METHODS.requestKeep.missing).toBe("this daemon takes no kept files");
  });
});

describe.each(TRANSPORTS)("request port bridge ($name)", ({ worker }) => {
  describe("answered", () => {
    let fixture: OpenFixture;
    let calls: Array<{ readonly method: PortMethod; readonly args: unknown[] }>;
    let writeWaits: number[];

    beforeAll(async () => {
      calls = [];
      writeWaits = [];
      const record = (method: PortMethod, ...args: unknown[]) => calls.push({ method, args });
      fixture = await openDesk(
        worker,
        {
          onActivity: () => record("onActivity"),
          onNudge: () => record("onNudge"),
          requestRetries: async () => {
            record("requestRetries");
          },
          requestPromotion: async (...args) => {
            record("requestPromotion", ...args);
          },
          requestFocus: async (...args) => {
            record("requestFocus", ...args);
          },
          requestFullSuite: async (req) => {
            record("requestFullSuite", req);
            return CHECKPOINT;
          },
          requestSlowSuite: async () => {
            record("requestSlowSuite");
            return { revision: 3 as RevisionNumber, queued: 2, coveredId: "cov-slow" };
          },
          requestGroup: async (group, _held, paths, options) => {
            record("requestGroup", group, paths, options);
            if (group === "missing-group") return null;
            return paths === undefined
              ? { revision: 4 as RevisionNumber, queued: 1, coveredId: "cov-group" }
              : { revision: 5 as RevisionNumber, queued: 1, narrow: NARROW };
          },
          requestSync: async (paths, read) => {
            record("requestSync", paths, read);
            return SYNC_ANSWER;
          },
          requestHold: async () => {
            record("requestHold");
            return true;
          },
          requestResume: async () => {
            record("requestResume");
          },
          requestRemoteSleep: async () => {
            record("requestRemoteSleep");
            return SLEEP_OUTCOME;
          },
          requestExecBegin: async (token) => {
            record("requestExecBegin", token);
            return EXEC_BEGIN_OUTCOME;
          },
          requestExecEnd: async (token) => {
            record("requestExecEnd", token);
            return EXEC_END_OUTCOME;
          },
          commitAsk: (req) => record("commitAsk", req),
          requestWrite: async (batch) => {
            record("requestWrite", batch);
          },
          onWriteWait: (waitMs) => {
            writeWaits.push(waitMs);
          },
          requestImport: async (req) => {
            record("requestImport", req);
            return IMPORT_OUTCOME;
          },
          requestKeep: async (req) => {
            record("requestKeep", req);
            return KEEP_OUTCOME;
          },
          onStop: () => record("onStop"),
          onStepDown: (version) => record("onStepDown", version),
          onFailure: () => {},
        },
        { storeSchema: SCHEMA, commit: true },
      );
      await setPhaseAndWait(fixture, "ready");
    });

    afterAll(() => fixture.close());
    beforeEach(() => {
      calls.length = 0;
      writeWaits.length = 0;
    });

    it.each(ASK_ROWS)("$name", async (row) => {
      const first = await send(fixture.socketPath, row.request("answered"));
      const requestId = requestIdOf(first);
      const settled = await pollStatus(fixture.socketPath, row.status(requestId), row.settled);
      expect(settled).toEqual(row.answered(requestId));
      expect(calls).toContainEqual(row.expectedCall);
      if (row.name === "write") {
        // Transport difference (by design): only the worker posts a queue timestamp to `onWriteWait`.
        if (worker) {
          expect(writeWaits).toHaveLength(1);
          expect(writeWaits[0]).toBeGreaterThanOrEqual(0);
        } else {
          expect(writeWaits).toEqual([]);
        }
      }
    });

    it("run-group unknown group", async () => {
      const first = await send(fixture.socketPath, { type: "run-group", group: "missing-group" });
      const requestId = requestIdOf(first);
      const settled = await pollStatus(
        fixture.socketPath,
        { type: "run-group-status", requestId },
        (r) => r.ok && r.type === "run-group" && r.unknown,
      );
      expect(settled).toEqual({
        schemaVersion: S,
        ok: true,
        type: "run-group",
        requestId,
        group: "missing-group",
        requested: null,
        unknown: true,
        error: null,
        holder: null,
      });
    });

    it.each(FIRE_ROWS)("$name", async ({ request, answer, expectedCall }) => {
      expect(await send(fixture.socketPath, request)).toEqual(answer);
      await expect.poll(() => calls).toContainEqual(expectedCall);
    });
  });

  describe("failed", () => {
    let fixture: OpenFixture;
    let errors: string[];
    const reject = () => Promise.reject(new Error(NOT_RUNNING));
    const syncThrow = () => {
      throw new Error(NOT_RUNNING);
    };

    beforeAll(async () => {
      errors = [];
      fixture = await openDesk(
        worker,
        {
          onActivity: () => {},
          onNudge: syncThrow,
          requestRetries: reject,
          requestPromotion: reject,
          requestFocus: reject,
          requestFullSuite: reject,
          requestSlowSuite: reject,
          requestGroup: reject,
          requestSync: reject,
          requestHold: reject,
          requestResume: reject,
          requestRemoteSleep: reject,
          requestExecBegin: reject,
          requestExecEnd: reject,
          commitAsk: syncThrow,
          requestWrite: reject,
          requestImport: reject,
          requestKeep: reject,
          onStop: syncThrow,
          onStepDown: syncThrow,
          onFailure: (err) => errors.push(`failure:${err.message}`),
          onError: (err) => errors.push(err.message),
        },
        { storeSchema: SCHEMA, commit: true },
      );
      await setPhaseAndWait(fixture, "ready");
    });

    afterAll(() => fixture.close());
    beforeEach(() => {
      errors.length = 0;
    });

    it.each(ASK_ROWS)("$name", async (row) => {
      const first = await send(fixture.socketPath, row.request("failed"));
      const requestId = requestIdOf(first);
      const settled = await pollStatus(fixture.socketPath, row.status(requestId), row.settled);
      expect(settled).toEqual(row.failed(requestId, worker));
    });

    it.each(FIRE_ROWS)("$name", async ({ request, tell }) => {
      expect(await send(fixture.socketPath, request)).toMatchObject({
        ok: true,
        type: request.type,
      });
      if (tell) {
        await expect.poll(() => errors).toContain(NOT_RUNNING);
      } else {
        expect(await send(fixture.socketPath, { type: "ping" })).toMatchObject({ ok: true });
        expect(errors).toEqual([]);
      }
    });
  });

  describe("stopping", () => {
    let fixture: OpenFixture;
    let called: PortMethod[];

    beforeAll(async () => {
      called = [];
      const hit = (method: PortMethod) => () => {
        called.push(method);
      };
      const hitAsync = (method: PortMethod) => async () => {
        called.push(method);
      };
      fixture = await openDesk(
        worker,
        {
          onActivity: () => {},
          onNudge: hit("onNudge"),
          requestRetries: hitAsync("requestRetries"),
          requestPromotion: hitAsync("requestPromotion"),
          requestFocus: hitAsync("requestFocus"),
          requestFullSuite: async () => {
            called.push("requestFullSuite");
            return CHECKPOINT;
          },
          requestSlowSuite: async () => {
            called.push("requestSlowSuite");
            return { revision: 1 as RevisionNumber, queued: 0 };
          },
          requestGroup: async () => {
            called.push("requestGroup");
            return null;
          },
          requestSync: async () => {
            called.push("requestSync");
            return SYNC_ANSWER;
          },
          requestHold: async () => {
            called.push("requestHold");
            return false;
          },
          requestResume: hitAsync("requestResume"),
          requestRemoteSleep: async () => {
            called.push("requestRemoteSleep");
            return SLEEP_OUTCOME;
          },
          requestExecBegin: async () => {
            called.push("requestExecBegin");
            return EXEC_BEGIN_OUTCOME;
          },
          requestExecEnd: async () => {
            called.push("requestExecEnd");
            return EXEC_END_OUTCOME;
          },
          commitAsk: hit("commitAsk"),
          requestWrite: hitAsync("requestWrite"),
          requestImport: async () => {
            called.push("requestImport");
            return IMPORT_OUTCOME;
          },
          requestKeep: async () => {
            called.push("requestKeep");
            return KEEP_OUTCOME;
          },
          onStop: hit("onStop"),
          onStepDown: hit("onStepDown"),
          onFailure: () => {},
        },
        { storeSchema: SCHEMA, commit: true },
      );
      await setPhaseAndWait(fixture, "stopping");
    });

    afterAll(() => fixture.close());
    beforeEach(() => {
      called.length = 0;
    });

    it.each(ASK_ROWS)("refuses $name", async (row) => {
      expect(await send(fixture.socketPath, row.request("stopping"))).toEqual({
        schemaVersion: S,
        ok: false,
        error: "daemon is stopping",
      });
      expect(called).toEqual([]);
    });

    it.each(FIRE_ROWS)("$name", async ({ request, expectedCall, refusedWhenStopping }) => {
      const answer = await send(fixture.socketPath, request);
      if (refusedWhenStopping) {
        expect(answer).toEqual({ schemaVersion: S, ok: false, error: "daemon is stopping" });
        expect(called).toEqual([]);
      } else {
        expect(answer).toMatchObject({ ok: true, type: request.type });
        await expect.poll(() => called).toContain(expectedCall.method);
      }
    });
  });

  describe("event missing", () => {
    let fixture: OpenFixture;

    beforeAll(async () => {
      fixture = await openDesk(
        worker,
        {
          onActivity: () => {},
          requestFullSuite: () => new Promise(() => {}),
          requestSlowSuite: () => new Promise(() => {}),
          requestSync: () => new Promise(() => {}),
          onStop: () => {},
          onStepDown: () => {},
          onFailure: () => {},
        },
        // `storeSchema` and `commit` set so handlers look at event presence alone.
        { storeSchema: SCHEMA, commit: true },
      );
      await setPhaseAndWait(fixture, "ready");
    });

    afterAll(() => fixture.close());

    it.each(ASK_ROWS.filter((row) => row.missing !== null))("$name", async (row) => {
      const first = await send(fixture.socketPath, row.request("missing"));
      const { missing } = row;
      if (missing === null) throw new Error("unexpected required ask");
      if (!missing.immediateInThread) {
        const requestId = requestIdOf(first);
        const settled = await pollStatus(fixture.socketPath, row.status(requestId), row.settled);
        expect(settled).toEqual(missing.settled(requestId, worker));
      } else if (worker) {
        const requestId = requestIdOf(first);
        const settled = await pollStatus(fixture.socketPath, row.status(requestId), row.settled);
        expect(settled).toEqual(missing.workerSettled(requestId));
      } else {
        expect(first).toEqual({ schemaVersion: S, ok: false, error: missing.inThreadError });
      }
    });

    it.each(FIRE_ROWS.filter((row) => row.missing !== null))("$name", async (row) => {
      const answer = await send(fixture.socketPath, row.request);
      const { missing } = row;
      if (missing === null) throw new Error("unexpected required fire");
      if (missing === "same-ok") {
        expect(answer).toEqual(row.answer);
      } else {
        expect(answer).toEqual(
          worker ? row.answer : { schemaVersion: S, ok: false, error: missing.inThreadError },
        );
      }
    });
  });

  it("delivers run-group held progress while pending and ignores it after reply", async () => {
    const state: {
      reportHeld: Held | null;
      resolveGroup: ((value: GroupRequested | null) => void) | null;
    } = { reportHeld: null, resolveGroup: null };
    const fixture = await openDesk(worker, {
      onActivity: () => {},
      requestFullSuite: () => new Promise(() => {}),
      requestSlowSuite: () => new Promise(() => {}),
      requestSync: () => new Promise(() => {}),
      requestGroup: (_group, held) => {
        state.reportHeld = held;
        return new Promise((resolve) => {
          state.resolveGroup = resolve;
        });
      },
      onStop: () => {},
      onStepDown: () => {},
      onFailure: () => {},
    });
    try {
      await setPhaseAndWait(fixture, "ready");
      const first = await send(fixture.socketPath, { type: "run-group", group: "slow" });
      const requestId = requestIdOf(first);
      await expect.poll(() => state.reportHeld !== null).toBe(true);
      state.reportHeld?.({ kind: "scheduler", operation: "keying", since: Date.now() as EpochMs });
      const heldStatus = await pollStatus(
        fixture.socketPath,
        { type: "run-group-status", requestId },
        (r) => r.ok && r.type === "run-group" && r.holder?.kind === "scheduler",
      );
      expect(heldStatus).toMatchObject({
        ok: true,
        type: "run-group",
        holder: {
          kind: "scheduler",
          operation: "keying",
          heldMs: expect.any(Number),
          step: null,
        },
      });

      state.resolveGroup?.({ revision: 9 as RevisionNumber, queued: 2 });
      const done = await pollStatus(
        fixture.socketPath,
        { type: "run-group-status", requestId },
        (r) => r.ok && r.type === "run-group" && r.requested !== null,
      );
      expect(done).toMatchObject({ ok: true, type: "run-group", holder: null });

      // Late progress after the reply is dropped.
      state.reportHeld?.({ kind: "listing", revision: 10 });
      const afterLate = await send(fixture.socketPath, { type: "run-group-status", requestId });
      expect(afterLate).toMatchObject({ ok: true, type: "run-group", holder: null });
    } finally {
      await fixture.close();
    }
  });
});
