import { randomUUID } from "node:crypto";
import { PAYLOAD_SCHEMA_VERSION, type PayloadSchemaVersion } from "../types/common.js";
import type { DaemonErrorResponse, DaemonRequest, DaemonResponse } from "../types/daemon.js";
import type {
  ImportOutcome,
  ImportRequest,
  KeepOutcome,
  KeepRequest,
} from "../types/daemon-writes.js";
import type { HandlerContext } from "./handlers.js";
import type { RequestDesk } from "./request-desk.js";
import type { groupRequests } from "./run-group.js";
import type { WriteDesk } from "./write-desk.js";

/*
 * Generic builders and per-socket state for `SOCKET_REQUESTS` (row 011-456).
 * Derived from `DaemonRequest` and `HandlerContext` so adding a request type
 * touches only `socket-requests.ts`, never this file.
 */

/**
 * Remembered ask requests kept per type for their `-status` re-asks; older
 * ones are dropped once a type's map exceeds this bound.
 */
export const MAX_REQUESTS = 32;

export function errorResponse(error: string): DaemonErrorResponse {
  return { schemaVersion: PAYLOAD_SCHEMA_VERSION, ok: false, error };
}

/** Long-lived per-socket sessions owned by `createHandlers`. */
export interface SocketSessions {
  readonly groups: ReturnType<typeof groupRequests>;
  readonly writes: WriteDesk | null;
  readonly imports: RequestDesk<"import", ImportRequest, ImportOutcome> | null;
  readonly keeps: RequestDesk<"keep", KeepRequest, KeepOutcome> | null;
}

interface RememberedEntry {
  readonly answer: (context: HandlerContext) => DaemonResponse;
}

/** Per-socket mutable state passed to table handlers. */
export interface SocketState {
  readonly sessions: SocketSessions;
  readonly remembered: Map<string, Map<string, RememberedEntry>>;
}

export function createSocketState(sessions: SocketSessions): SocketState {
  return { sessions, remembered: new Map() };
}

export interface SocketRequest<R extends DaemonRequest> {
  readonly parse: (raw: Record<string, unknown>) => R | string;
  /** Row 021-16 / 021-20 / 023-40c: allow lines up to 32 MiB (`MAX_WRITE_LINE_BYTES`). */
  readonly longLine?: true;
  readonly handle: (request: R, context: HandlerContext, state: SocketState) => DaemonResponse;
}

export type SocketRequestTable = {
  readonly [T in DaemonRequest["type"]]: SocketRequest<Extract<DaemonRequest, { type: T }>>;
};

export interface Settled<V> {
  value: V | null;
  error: string | null;
}

type StatusType = Extract<DaemonRequest, { readonly requestId: string }>["type"];
type RememberedKey = {
  [T in DaemonRequest["type"]]: `${T}-status` extends StatusType ? T : never;
}[DaemonRequest["type"]];
type AskMethod = {
  [K in keyof HandlerContext]-?: NonNullable<HandlerContext[K]> extends (
    ...args: never[]
  ) => Promise<infer V>
    ? undefined extends V
      ? never
      : K
    : never;
}[keyof HandlerContext];
type SignalMethod = {
  [K in keyof HandlerContext]-?: NonNullable<HandlerContext[K]> extends (
    ...args: never[]
  ) => Promise<void> | void
    ? K
    : never;
}[keyof HandlerContext];
type SignalType = {
  [T in DaemonRequest["type"]]: {
    readonly schemaVersion: PayloadSchemaVersion;
    readonly ok: true;
    readonly type: T;
  } extends DaemonResponse
    ? T
    : never;
}[DaemonRequest["type"]];
type BareType = {
  [T in DaemonRequest["type"]]: keyof Extract<DaemonRequest, { type: T }> extends "type"
    ? T
    : never;
}[DaemonRequest["type"]];

type AbsentRule = { readonly now: string } | { readonly later: string };

function bucketOf(state: SocketState, key: string): Map<string, RememberedEntry> {
  let bucket = state.remembered.get(key);
  if (bucket === undefined) {
    bucket = new Map();
    state.remembered.set(key, bucket);
  }
  return bucket;
}

/** Remembers `requestId`; the oldest are dropped past `MAX_REQUESTS`. */
function remember(
  requests: Map<string, RememberedEntry>,
  requestId: string,
  entry: RememberedEntry,
): void {
  requests.set(requestId, entry);
  for (const old of requests.keys()) {
    if (requests.size <= MAX_REQUESTS) break;
    requests.delete(old);
  }
}

/** Identity helper so session entries share the `SocketRequest<R>` type. */
export function session<R extends DaemonRequest>(entry: SocketRequest<R>): SocketRequest<R> {
  return entry;
}

export function bare<T extends BareType>(type: T): () => Extract<DaemonRequest, { type: T }> {
  return () => ({ type }) as Extract<DaemonRequest, { type: T }>;
}

export function statusParser<T extends StatusType>(
  type: T,
): (raw: Record<string, unknown>) => Extract<DaemonRequest, { type: T }> | string {
  return (raw) => {
    if (typeof raw.requestId !== "string") return '"requestId" must be a string';
    return { type, requestId: raw.requestId } as Extract<DaemonRequest, { type: T }>;
  };
}

/**
 * Builder for remembered ask requests. Enforces the fixed order:
 * stopping check -> immediate capability check -> activity -> remember -> call (not awaited).
 */
export function remembered<
  K extends RememberedKey,
  M extends AskMethod,
  V = Awaited<ReturnType<NonNullable<HandlerContext[M]>>>,
>(spec: {
  readonly type: K;
  readonly method: M;
  readonly parse: (raw: Record<string, unknown>) => Extract<DaemonRequest, { type: K }> | string;
  readonly stopping: "refuse";
  readonly activity: boolean;
  readonly absent?: AbsentRule;
  readonly call: (
    fn: NonNullable<HandlerContext[M]>,
    request: Extract<DaemonRequest, { type: K }>,
  ) => Promise<V>;
  readonly answer: (
    requestId: string,
    settled: Readonly<Settled<V>>,
    context: HandlerContext,
  ) => DaemonResponse;
}): SocketRequest<Extract<DaemonRequest, { type: K }>> {
  return {
    parse: spec.parse,
    handle(request, context, state) {
      if (spec.stopping === "refuse" && context.phase() === "stopping") {
        return errorResponse("daemon is stopping");
      }
      const fn = context[spec.method] as NonNullable<HandlerContext[M]> | undefined;
      if (fn === undefined && spec.absent !== undefined && "now" in spec.absent) {
        return errorResponse(spec.absent.now);
      }
      if (spec.activity) context.onActivity();
      const requestId = randomUUID();
      const settled: Settled<V> = { value: null, error: null };
      remember(bucketOf(state, spec.type), requestId, {
        answer: (ctx) => spec.answer(requestId, settled, ctx),
      });
      const pending =
        fn !== undefined
          ? spec.call(fn, request)
          : Promise.reject(
              new Error(
                spec.absent !== undefined && "later" in spec.absent
                  ? spec.absent.later
                  : `missing ${String(spec.method)}`,
              ),
            );
      pending.then(
        (value) => {
          settled.value = value;
        },
        (error: unknown) => {
          settled.error = error instanceof Error ? error.message : String(error);
        },
      );
      return spec.answer(requestId, settled, context);
    },
  };
}

/** Status re-ask paired with a `remembered` entry. */
export function statusOf<K extends RememberedKey>(
  target: K,
): SocketRequest<Extract<DaemonRequest, { type: `${K}-status` }>> {
  return {
    parse: statusParser(`${target}-status` as `${K}-status`),
    handle(request, context, state) {
      const { requestId } = request as { readonly requestId: string };
      const entry = state.remembered.get(target)?.get(requestId);
      if (entry === undefined) return errorResponse(`unknown request id ${requestId}`);
      return entry.answer(context);
    },
  };
}

/** Fire-and-forget request (capability check -> activity -> call, never awaited). */
export function signal<T extends SignalType, M extends SignalMethod>(spec: {
  readonly type: T;
  readonly method: M;
  readonly parse: (raw: Record<string, unknown>) => Extract<DaemonRequest, { type: T }> | string;
  readonly activity: boolean;
  readonly absent?: { readonly now: string };
  readonly call: (
    fn: NonNullable<HandlerContext[M]>,
    request: Extract<DaemonRequest, { type: T }>,
  ) => Promise<void> | void;
}): SocketRequest<Extract<DaemonRequest, { type: T }>> {
  return {
    parse: spec.parse,
    handle(request, context) {
      const fn = context[spec.method] as NonNullable<HandlerContext[M]> | undefined;
      if (fn === undefined && spec.absent !== undefined) {
        return errorResponse(spec.absent.now);
      }
      if (spec.activity) context.onActivity();
      if (fn !== undefined) {
        const out = spec.call(fn, request);
        // A `() => void` callback (e.g. `() => log.push(...)`) may return a non-Promise value.
        if (
          out !== null &&
          typeof out === "object" &&
          "catch" in out &&
          typeof out.catch === "function"
        ) {
          out.catch(() => {});
        }
      }
      return { schemaVersion: PAYLOAD_SCHEMA_VERSION, ok: true, type: spec.type } as DaemonResponse;
    },
  };
}
