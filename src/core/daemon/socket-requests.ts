import type { CommitAskRequest, CommitReadRequest } from "../types/commit-ask.js";
import { type AbsolutePath, PAYLOAD_SCHEMA_VERSION, type RelativePath } from "../types/common.js";
import {
  type DaemonRequest,
  type DaemonResponse,
  daemonIncarnation,
  type PingResponse,
  type PromoteRequest,
  type RecordedRequest,
  type RunAllRequest,
  type RunGroupPathsRequest,
  type SyncRequest,
} from "../types/daemon.js";
import type { TestFileRef } from "../types/keys.js";
import type { NarrowRunOptions } from "../types/scheduler.js";
import type { HandlerContext } from "./handlers.js";
import { NO_EXEC } from "./requests-port.js";
import { parseKeep } from "./keep-protocol.js";
import { SLOW_NOT_SUPPORTED } from "./run-slow.js";
import {
  bare,
  createSocketState,
  errorResponse,
  MAX_REQUESTS,
  remembered,
  type SocketRequest,
  type SocketRequestTable,
  type SocketSessions,
  type SocketState,
  session,
  signal,
  statusOf,
  statusParser,
} from "./socket-request-builders.js";
import { isNewerVersion } from "./version.js";
import {
  parseImport,
  parseLease,
  parseRelease,
  parseWrite,
  parseWriteCancel,
  type WriteRequests,
} from "./write-protocol.js";

/*
 * Row 011-456 (card 6, `specifications/011-core/research/request-bridge.md`):
 * one socket request table covering every `DaemonRequest["type"]`. `protocol.ts`
 * parses and derives the 32 MiB line limit from it; `handlers.ts` dispatches
 * through it while keeping per-socket state and sessions (`WriteDesk`,
 * `RequestDesk`, `CommitDesk`, `groupRequests`, `ping`).
 */

const NO_WRITES = "this daemon takes no writes";
const NO_IMPORTS = "this daemon takes no imports";
const NO_KEEPS = "this daemon takes no kept files";

/** Row 023-34: a narrow request's options for the scheduler (`NarrowRunOptions`). */
export function narrowOptionsOf(request: RunGroupPathsRequest): NarrowRunOptions {
  return {
    ...(request.lead === true ? { lead: true } : {}),
    // Row 023-36 (T3): so the daemon flags the accepted request's files.
    ...(request.at === true ? { at: true } : {}),
  };
}

function writeSession<R extends WriteRequests>(
  parse: (raw: Record<string, unknown>) => R | string,
  longLine?: true,
): SocketRequest<R> {
  return session({
    parse,
    ...(longLine ? { longLine } : {}),
    handle: (request, context, { sessions }) =>
      sessions.writes?.answer(request, context.phase()) ?? errorResponse(NO_WRITES),
  });
}

/** Row 023-40c / 023-94: a commit daemon's ask, read or wake. */
function commitSession(
  context: HandlerContext,
  run: (desk: NonNullable<HandlerContext["commitDesk"]>) => DaemonResponse,
): DaemonResponse {
  const desk = context.commitDesk;
  if (desk === undefined) return errorResponse("this daemon serves no commit worktree");
  if (context.phase() === "stopping") return errorResponse("daemon is stopping");
  // D7.2: an ask and a read are activity: the commit daemon does not exit under a waiting call.
  context.onActivity();
  return run(desk);
}

/** Review wave-23 B2: `ping` with narrow requests not taken yet; none -> no `recorded` field. */
function pingAnswer(context: HandlerContext, recorded: readonly RecordedRequest[]): PingResponse {
  return {
    schemaVersion: PAYLOAD_SCHEMA_VERSION,
    ok: true,
    type: "ping",
    pid: process.pid,
    worktreeId: context.worktreeId,
    root: context.root,
    squealVersion: context.squealVersion,
    phase: context.phase(),
    startedAt: context.startedAt,
    ...(recorded.length === 0 ? {} : { recorded }),
  };
}

export const SOCKET_REQUESTS = {
  ping: session({
    parse: bare("ping"),
    handle: (_request, context, { sessions }) => pingAnswer(context, sessions.groups.recorded()),
  }),
  nudge: signal({
    type: "nudge",
    method: "onNudge",
    parse: bare("nudge"),
    activity: true,
    call: (fn) => fn(),
  }),
  retry: signal({
    type: "retry",
    method: "requestRetries",
    parse: bare("retry"),
    activity: true,
    call: (fn) => fn(),
  }),
  "run-all": remembered({
    type: "run-all",
    method: "requestFullSuite",
    parse: parseRunAll,
    stopping: "refuse",
    activity: true,
    call: (fn, r) =>
      fn({
        force: r.force === true,
        observeIgnored: r.observeIgnored === true,
        ...(r.lane === undefined ? {} : { lane: r.lane }),
      }),
    answer: (requestId, settled) => {
      const base = {
        schemaVersion: PAYLOAD_SCHEMA_VERSION,
        ok: true,
        type: "run-all",
        requestId,
        error: settled.error,
      } as const;
      if (settled.value === null) return { ...base, checkpoint: null };
      // Row 011-325: the id of its covered files beside `owner`, never in the checkpoint's row.
      const { owner, coveredId, ...checkpoint } = settled.value;
      return { ...base, checkpoint, owner, ...(coveredId === undefined ? {} : { coveredId }) };
    },
  }),
  "run-all-status": statusOf("run-all"),
  "run-slow": remembered({
    type: "run-slow",
    method: "requestSlowSuite",
    parse: bare("run-slow"),
    stopping: "refuse",
    activity: true,
    absent: { later: SLOW_NOT_SUPPORTED },
    call: (fn) => fn(),
    answer: (requestId, settled) => ({
      schemaVersion: PAYLOAD_SCHEMA_VERSION,
      ok: true,
      type: "run-slow",
      requestId,
      requested: settled.value,
      error: settled.error,
    }),
  }),
  "run-slow-status": statusOf("run-slow"),
  "run-group": session({
    parse: (raw) =>
      isText(raw.group)
        ? { type: "run-group", group: raw.group }
        : '"group" must be a non-empty string',
    handle(request, context, { sessions }) {
      if (context.phase() === "stopping") return errorResponse("daemon is stopping");
      context.onActivity();
      return sessions.groups.start(request.group);
    },
  }),
  "run-group-paths": session({
    parse: parseGroupPaths,
    handle(request, context, { sessions }) {
      // Row 019-49: a narrow run; row 023-34: the call's identity and whether it leads.
      if (context.phase() === "stopping") return errorResponse("daemon is stopping");
      context.onActivity();
      return sessions.groups.start(request.group, request.paths, narrowOptionsOf(request));
    },
  }),
  "run-group-status": session({
    parse: statusParser("run-group-status"),
    handle: (request, _context, { sessions }) =>
      sessions.groups.status(request.requestId) ??
      errorResponse(`unknown request id ${request.requestId}`),
  }),
  sync: remembered({
    type: "sync",
    method: "requestSync",
    parse: (raw) => parseSync(raw.paths, raw.read),
    stopping: "refuse",
    // A wait (`status --wait`) is use (D10 as amended, task 001-415).
    activity: true,
    absent: { now: "this daemon cannot sync" },
    call: (fn, r) => fn(r.paths, r.read),
    answer: (requestId, settled, context) => ({
      schemaVersion: PAYLOAD_SCHEMA_VERSION,
      ok: true,
      type: "sync",
      requestId,
      revision: settled.value?.revision ?? null,
      error: settled.error,
      moves: true,
      incarnation: daemonIncarnation(context),
      ...(settled.value?.readers === undefined ? {} : { readers: settled.value.readers }),
    }),
  }),
  "sync-status": statusOf("sync"),
  promote: signal({
    type: "promote",
    method: "requestPromotion",
    parse: parsePromote,
    activity: true,
    absent: { now: "this daemon cannot promote" },
    call: (fn, r) => fn(r.testFiles, r.withinMs, r.wakeCatchUp, r.selected),
  }),
  focus: signal({
    type: "focus",
    method: "requestFocus",
    parse: parseFocus,
    activity: true,
    absent: { now: "this daemon cannot focus" },
    call: (fn, r) => fn(r.testFiles, r.texts, r.withinMs),
  }),
  stop: signal({
    type: "stop",
    method: "onStop",
    parse: bare("stop"),
    activity: false,
    call: (fn) => fn(),
  }),
  "step-down": session({
    parse: (raw) =>
      typeof raw.version === "string"
        ? { type: "step-down", version: raw.version }
        : '"version" must be a string',
    handle(request, context) {
      const steppingDown = isNewerVersion(request.version, context.squealVersion);
      if (steppingDown) context.onStepDown(request.version);
      return {
        schemaVersion: PAYLOAD_SCHEMA_VERSION,
        ok: true,
        type: "step-down",
        squealVersion: context.squealVersion,
        steppingDown,
      };
    },
  }),
  hold: remembered({
    type: "hold",
    method: "requestHold",
    parse: bare("hold"),
    stopping: "refuse",
    activity: false,
    absent: { now: "this daemon cannot hold" },
    call: (fn) => fn(),
    answer: (requestId, settled) => ({
      schemaVersion: PAYLOAD_SCHEMA_VERSION,
      ok: true,
      type: "hold",
      requestId,
      settled: settled.value !== null || settled.error !== null,
      holding: settled.value,
      error: settled.error,
    }),
  }),
  "hold-status": statusOf("hold"),
  resume: signal({
    type: "resume",
    method: "requestResume",
    parse: bare("resume"),
    activity: false,
    absent: { now: "this daemon cannot hold" },
    call: (fn) => fn(),
  }),
  lease: writeSession(parseLease),
  release: writeSession(parseRelease),
  write: writeSession(parseWrite, true),
  "write-status": writeSession(statusParser("write-status")),
  "write-cancel": writeSession(parseWriteCancel),
  import: session({
    parse: parseImport,
    handle: (request, context, { sessions }) =>
      sessions.imports?.take(request, context.phase()) ?? errorResponse(NO_IMPORTS),
  }),
  "import-status": session({
    parse: statusParser("import-status"),
    handle: (request, _context, { sessions }) =>
      sessions.imports?.status(request.requestId) ?? errorResponse(NO_IMPORTS),
  }),
  keep: session({
    parse: parseKeep,
    longLine: true,
    handle: (request, context, { sessions }) =>
      sessions.keeps?.take(request, context.phase()) ?? errorResponse(NO_KEEPS),
  }),
  "keep-status": session({
    parse: statusParser("keep-status"),
    handle: (request, _context, { sessions }) =>
      sessions.keeps?.status(request.requestId) ?? errorResponse(NO_KEEPS),
  }),
  "commit-ask": session({
    parse: parseCommitAsk,
    longLine: true,
    handle: (request, context) => commitSession(context, (desk) => desk.ask(request)),
  }),
  "commit-read": session({
    parse: parseCommitRead,
    handle: (request, context) => commitSession(context, (desk) => desk.read(request)),
  }),
  "commit-wake": session({
    parse: bare("commit-wake"),
    handle: (_request, context) => commitSession(context, (desk) => desk.wake()),
  }),
  "remote-sleep": remembered({
    type: "remote-sleep",
    method: "requestRemoteSleep",
    parse: bare("remote-sleep"),
    stopping: "refuse",
    activity: false,
    absent: { now: "this daemon has no remote lane to sleep" },
    call: (fn) => fn(),
    answer: (requestId, settled) => ({
      schemaVersion: PAYLOAD_SCHEMA_VERSION,
      ok: true,
      type: "remote-sleep",
      requestId,
      settled: settled.value !== null || settled.error !== null,
      outcome: settled.value,
      error: settled.error,
    }),
  }),
  "remote-sleep-status": statusOf("remote-sleep"),
  // Spec 030 D3 (row 030-03): `squeal exec`'s begin and end, remembered like `remote-sleep`.
  "exec-begin": remembered({
    type: "exec-begin",
    method: "requestExecBegin",
    parse: tokenParser("exec-begin"),
    stopping: "refuse",
    activity: false,
    absent: { now: NO_EXEC },
    call: (fn, request) => fn(request.token),
    answer: (requestId, settled) => ({
      schemaVersion: PAYLOAD_SCHEMA_VERSION,
      ok: true,
      type: "exec-begin",
      requestId,
      settled: settled.value !== null || settled.error !== null,
      outcome: settled.value,
      error: settled.error,
    }),
  }),
  "exec-begin-status": statusOf("exec-begin"),
  "exec-end": remembered({
    type: "exec-end",
    method: "requestExecEnd",
    parse: tokenParser("exec-end"),
    // A stopping daemon's exit closes the channel anyway; the end is still answered.
    stopping: "refuse",
    activity: false,
    absent: { now: NO_EXEC },
    call: (fn, request) => fn(request.token),
    answer: (requestId, settled) => ({
      schemaVersion: PAYLOAD_SCHEMA_VERSION,
      ok: true,
      type: "exec-end",
      requestId,
      settled: settled.value !== null || settled.error !== null,
      outcome: settled.value,
      error: settled.error,
    }),
  }),
  "exec-end-status": statusOf("exec-end"),
} satisfies SocketRequestTable;

export function dispatchSocketRequest<R extends DaemonRequest>(
  request: R,
  context: HandlerContext,
  state: SocketState,
): DaemonResponse {
  // `SOCKET_REQUESTS` is indexed by `request.type`; TS cannot correlate the union key with `R`.
  const entry = SOCKET_REQUESTS[request.type] as unknown as SocketRequest<R>;
  return entry.handle(request, context, state);
}

export {
  createSocketState,
  errorResponse,
  MAX_REQUESTS,
  type SocketRequest,
  type SocketRequestTable,
  type SocketSessions,
  type SocketState,
};

function parseRunAll(request: Record<string, unknown>): RunAllRequest | string {
  if (request.force !== undefined && typeof request.force !== "boolean") {
    return '"force" must be true or false';
  }
  if (request.observeIgnored !== undefined && typeof request.observeIgnored !== "boolean") {
    return '"observeIgnored" must be true or false';
  }
  if (request.lane !== undefined && request.lane !== "fast" && request.lane !== "slow") {
    return '"lane" must be "fast" or "slow"';
  }
  return {
    type: "run-all",
    force: request.force === true,
    ...(request.observeIgnored === true ? { observeIgnored: true } : {}),
    ...(request.lane === undefined ? {} : { lane: request.lane }),
  };
}

/** Spec 011 C15: a named wait's promotion; row 024-01, `wakeCatchUp`; row 011-445, `selected`. */
function parsePromote(request: Record<string, unknown>): PromoteRequest | string {
  const { testFiles, withinMs, wakeCatchUp, selected } = request;
  if (!Array.isArray(testFiles) || !testFiles.every(isTestFileRef)) {
    return '"testFiles" must be a list of { project, path } strings';
  }
  if (typeof withinMs !== "number" || !Number.isFinite(withinMs) || withinMs < 0) {
    return '"withinMs" must be a number of milliseconds';
  }
  if (wakeCatchUp !== undefined && typeof wakeCatchUp !== "boolean") {
    return '"wakeCatchUp" must be a boolean';
  }
  if (selected !== undefined && !(Number.isInteger(selected) && (selected as number) >= 0)) {
    return '"selected" must be a count of test files';
  }
  const refs = testFiles.map(({ project, path }) => ({ project, path }));
  const wake = wakeCatchUp === true ? { wakeCatchUp: true as const } : {};
  const count = selected === undefined ? {} : { selected: selected as number };
  return { type: "promote", testFiles: refs, withinMs, ...wake, ...count };
}

function parseFocus(
  request: Record<string, unknown>,
): Extract<DaemonRequest, { type: "focus" }> | string {
  const { testFiles, texts, withinMs } = request;
  if (!Array.isArray(testFiles) || !testFiles.every(isTestFileRef)) {
    return '"testFiles" must be a list of { project, path } strings';
  }
  if (!Array.isArray(texts) || texts.length === 0 || !texts.every(isText)) {
    return '"texts" must be a list of non-empty strings';
  }
  if (typeof withinMs !== "number" || !Number.isFinite(withinMs) || withinMs < 0) {
    return '"withinMs" must be a number of milliseconds';
  }
  const refs = testFiles.map(({ project, path }) => ({ project, path }));
  return { type: "focus", testFiles: refs, texts: [...texts], withinMs };
}

/** Row 023-40c (spec 023 D7.3 as amended): a commit daemon's ask. */
function parseCommitAsk(request: Record<string, unknown>): CommitAskRequest | string {
  const { owner, changed, named, allMissing, root } = request;
  if (root !== undefined && !isText(root)) return '"root" must be a non-empty string';
  if (!isText(owner)) return '"owner" must be a non-empty string';
  if (!Array.isArray(changed) || !changed.every(isText))
    return '"changed" must be a list of non-empty strings';
  if (!Array.isArray(named) || !named.every(isText))
    return '"named" must be a list of non-empty strings';
  if (typeof allMissing !== "boolean") return '"allMissing" must be true or false';
  return {
    type: "commit-ask",
    owner,
    changed: changed as RelativePath[],
    named: named as RelativePath[],
    allMissing,
    ...(root === undefined ? {} : { root: root as AbsolutePath }),
  };
}

/** Row 023-40c: a read of a commit daemon's asks. */
function parseCommitRead(request: Record<string, unknown>): CommitReadRequest | string {
  const { owners } = request;
  if (owners === undefined) return { type: "commit-read" };
  if (!Array.isArray(owners) || !owners.every(isText))
    return '"owners" must be a list of non-empty strings';
  return { type: "commit-read", owners: [...owners] };
}

/** Row 011-234: a sync with a named wait's source paths, whose readers its answer names. */
function parseSync(paths: unknown, read: unknown): SyncRequest | string {
  // Spec 026 D14.5 (row 026-44, agreed with coordinator 89a1b584): absent is a wait.
  if (read !== undefined && read !== "snapshot" && read !== "wait") {
    return '"read" must be "snapshot" or "wait"';
  }
  const kind = read === "snapshot" ? { read: "snapshot" as const } : {};
  if (paths === undefined) return { type: "sync", ...kind };
  if (!Array.isArray(paths) || !paths.every(isText)) {
    return '"paths" must be a list of non-empty strings';
  }
  return { type: "sync", paths: [...paths], ...kind };
}

/** Row 019-49: a narrow run names its group and at least one path. */
function parseGroupPaths(request: Record<string, unknown>): RunGroupPathsRequest | string {
  const { group, paths, at, lead } = request;
  if (!isText(group)) return '"group" must be a non-empty string';
  if (!Array.isArray(paths) || paths.length === 0 || !paths.every(isText)) {
    return '"paths" must be a non-empty list of non-empty strings';
  }
  if (at !== undefined && at !== true) return '"at" must be true when given';
  // Row 023-34 (review wave-20 B2): the call named its files. Row 023-41: an `owner` an
  // older CLI sends is ignored; the covered-files id keys the `at` flag.
  if (lead !== undefined && lead !== true) return '"lead" must be true when given';
  return {
    type: "run-group-paths",
    group,
    paths: [...paths],
    ...(at === true ? { at } : {}),
    ...(lead === true ? { lead } : {}),
  };
}

/** Spec 030 D3: an `exec-begin` or `exec-end` names its command hold's token. */
function tokenParser<T extends "exec-begin" | "exec-end">(
  type: T,
): (raw: Record<string, unknown>) => Extract<DaemonRequest, { type: T }> | string {
  return (raw) =>
    isText(raw.token)
      ? ({ type, token: raw.token } as Extract<DaemonRequest, { type: T }>)
      : '"token" must be a non-empty string';
}

function isTestFileRef(value: unknown): value is TestFileRef {
  if (typeof value !== "object" || value === null) return false;
  const { project, path } = value as Record<string, unknown>;
  return typeof project === "string" && typeof path === "string";
}

function isText(value: unknown): value is string {
  return typeof value === "string" && value.length > 0;
}
