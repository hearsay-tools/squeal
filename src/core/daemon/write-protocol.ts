import { isAbsolute } from "node:path";
import type { WorktreeId } from "../types/common.js";
import type {
  ImportRequest,
  ImportStatusRequest,
  KeepRequest,
  KeepStatusRequest,
  LeaseProcess,
  LeaseRequest,
  ReleaseRequest,
  WriteCancelRequest,
  WriteRequest,
  WriteStatusRequest,
} from "../types/daemon-writes.js";
import { parseBatch } from "./write-batch.js";

export type WriteRequests =
  | LeaseRequest
  | ReleaseRequest
  | WriteRequest
  | WriteStatusRequest
  | WriteCancelRequest;

const TYPES = new Set(["lease", "release", "write", "write-status", "write-cancel"]);

/** Whether `request` is one of the requests that send writes. */
export function isWriteRequest(request: { readonly type: string }): request is WriteRequests {
  return TYPES.has(request.type);
}

/** Spec 021 D15 (row 021-20): `squeal import`'s requests. */
export type ImportRequests = ImportRequest | ImportStatusRequest;

/** Spec 021 D15 (row 021-20, part two): the code gate's kept files' requests. */
export type KeepRequests = KeepRequest | KeepStatusRequest;

/** A lease request; `token` (row 011-439), when sent, is a non-empty string. */
export function parseLease(request: Record<string, unknown>): LeaseRequest | string {
  if (!isText(request.worktreeId)) return '"worktreeId" must be a non-empty string';
  if (typeof request.holder !== "string") return '"holder" must be a string';
  const process = parseProcess(request.process);
  if (typeof process === "string") return process;
  if (request.token !== undefined && !isText(request.token)) {
    return '"token" must be a non-empty string';
  }
  return {
    type: "lease",
    worktreeId: request.worktreeId as WorktreeId,
    holder: request.holder,
    ...(process === null ? {} : { process }),
    ...(request.token === undefined ? {} : { token: request.token }),
  };
}

/** A lease release request. */
export function parseRelease(request: Record<string, unknown>): ReleaseRequest | string {
  if (!isText(request.worktreeId)) return '"worktreeId" must be a non-empty string';
  if (!isText(request.token)) return '"token" must be a non-empty string';
  return {
    type: "release",
    worktreeId: request.worktreeId as WorktreeId,
    token: request.token,
    ...(request.leaving === true ? { leaving: true } : {}),
  };
}

/** Spec 021 D22.4 (row 021-36): a store process's batch withdrawn. */
export function parseWriteCancel(request: Record<string, unknown>): WriteCancelRequest | string {
  if (!isText(request.worktreeId)) return '"worktreeId" must be a non-empty string';
  if (!isText(request.seq)) return '"seq" must be a non-empty string';
  return { type: "write-cancel", worktreeId: request.worktreeId as WorktreeId, seq: request.seq };
}

/** A batch the daemon writes, every statement checked (`parseBatch`). */
export function parseWrite(request: Record<string, unknown>): WriteRequest | string {
  const { worktreeId, storeSchema, token, release } = request;
  if (!isText(worktreeId)) return '"worktreeId" must be a non-empty string';
  if (!Number.isInteger(storeSchema)) return '"storeSchema" must be an integer';
  if (token !== null && !isText(token)) return '"token" must be a non-empty string or null';
  if (typeof release !== "boolean") return '"release" must be true or false';
  const batch = parseBatch(request.batch);
  if (typeof batch === "string") return batch;
  const queued = parseQueued(request);
  if (typeof queued === "string") return queued;
  return {
    type: "write",
    worktreeId: worktreeId as WorktreeId,
    storeSchema: storeSchema as number,
    token,
    release,
    batch,
    ...queued,
  };
}

const KINDS = new Set(["edit", "record", "prune"]);

/** Spec 021 D22 (row 021-36): a store process's fields of a write, each optional. */
function parseQueued(
  request: Record<string, unknown>,
): Pick<WriteRequest, "kind" | "splittable" | "seq"> | string {
  const { kind, splittable, seq } = request;
  if (kind !== undefined && !KINDS.has(kind as string)) {
    return '"kind" must be "edit", "record" or "prune"';
  }
  if (splittable !== undefined && typeof splittable !== "boolean") {
    return '"splittable" must be true or false';
  }
  if (seq !== undefined && !isText(seq)) return '"seq" must be a non-empty string';
  return {
    ...(kind === undefined ? {} : { kind: kind as NonNullable<WriteRequest["kind"]> }),
    ...(splittable === undefined ? {} : { splittable }),
    ...(seq === undefined ? {} : { seq: seq as string }),
  };
}

/** An export file the daemon is to import (row 021-20). */
export function parseImport(request: Record<string, unknown>): ImportRequest | string {
  const { worktreeId, storeSchema, file, fileHash, dryRun } = request;
  if (!isText(worktreeId)) return '"worktreeId" must be a non-empty string';
  if (!Number.isInteger(storeSchema)) return '"storeSchema" must be an integer';
  if (!isText(file) || !isAbsolute(file)) return '"file" must be an absolute path';
  if (typeof fileHash !== "string" || !/^[0-9a-f]{64}$/.test(fileHash)) {
    return '"fileHash" must be a SHA-256 in hex';
  }
  if (typeof dryRun !== "boolean") return '"dryRun" must be true or false';
  return {
    type: "import",
    worktreeId: worktreeId as WorktreeId,
    storeSchema: storeSchema as number,
    file,
    fileHash,
    dryRun,
  };
}

/** A lease's process (review 0.1.442 B3); `null` when the request names none. */
function parseProcess(value: unknown): LeaseProcess | null | string {
  if (value === undefined) return null;
  const { pid, startTime, pidNamespace } = (value ?? {}) as Record<string, unknown>;
  if (!Number.isInteger(pid) || (pid as number) <= 0) return '"process.pid" must be a pid';
  if (startTime !== null && !Number.isInteger(startTime)) {
    return '"process.startTime" must be an integer or null';
  }
  if (pidNamespace !== null && typeof pidNamespace !== "string") {
    return '"process.pidNamespace" must be a string or null';
  }
  return { pid, startTime, pidNamespace } as LeaseProcess;
}

function isText(value: unknown): value is string {
  return typeof value === "string" && value.length > 0;
}
