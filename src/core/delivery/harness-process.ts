import { readFileSync, readlinkSync } from "node:fs";
import { isRecord } from "../fs/json.js";
import type { WorktreeId } from "../types/common.js";
import type { Consumer } from "../types/delivery.js";
import { type Store, worktreeMetaKey } from "../types/store.js";
import type { HarnessProcess } from "../types/store-records.js";
import { readRow, writeRow } from "./session-rows/io.js";
import { CLEAR, defineRow } from "./session-rows/row.js";
import { readAll } from "./slots.js";

/*
 * The harness process each consumer registered from, and whether it is gone
 * (lessons, defect 24; `research/harness-process-liveness.md`). Linux only:
 * without `/proc` nothing is recorded and the consumer keeps the 12 hour
 * expiry (D10).
 */

/** The fields of `/proc/<pid>/stat` Squeal reads. */
export interface ProcStat {
  /** Field 2, the command name without its parentheses. */
  readonly comm: string;
  /** Field 3: `R`, `S`, `Z`, ... */
  readonly state: string;
  /** Field 4. */
  readonly ppid: number;
  /** Field 22, clock ticks after boot. */
  readonly startTime: number;
}

/**
 * Reads `/proc/<pid>/stat`; `null` when the process does not exist. Fields
 * are counted after the last `)`, since the command name may hold spaces and
 * parentheses. Any other failure throws.
 */
export function readProcStat(pid: number): ProcStat | null {
  let text: string;
  try {
    text = readFileSync(`/proc/${pid}/stat`, "utf8");
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") return null;
    throw error;
  }
  const open = text.indexOf("(");
  const close = text.lastIndexOf(")");
  const rest = text.slice(close + 2).split(" ");
  const ppid = Number(rest[1]);
  const startTime = Number(rest[19]);
  if (open < 0 || close < open || !Number.isInteger(ppid) || !Number.isInteger(startTime)) {
    throw new Error(`unreadable /proc/${pid}/stat`);
  }
  return { comm: text.slice(open + 1, close), state: rest[0] ?? "", ppid, startTime };
}

/** This process's PID namespace, `pid:[4026531836]`; `null` without `/proc`. */
export function pidNamespace(): string | null {
  try {
    return readlinkSync("/proc/self/ns/pid");
  } catch {
    return null;
  }
}

/**
 * True when `harness` is surely gone: its stat file is missing, its start time
 * differs (the PID was reused) or it is a zombie. A process in another PID
 * namespace than `namespace`, or one whose stat cannot be read, is not known
 * to be gone.
 */
export function harnessGone(harness: HarnessProcess, namespace: string | null): boolean {
  try {
    return harnessAlive(harness, namespace, readProcStat) === false;
  } catch {
    return false;
  }
}

/**
 * `harnessGone`'s rule over `statOf`, the stat of a PID or `null` without
 * one: `false` when `harness` is surely gone, `null` in another PID namespace
 * than `namespace`, where its PID names another process. A stat without a
 * state is not a zombie's.
 */
export function harnessAlive(
  harness: HarnessProcess,
  namespace: string | null,
  statOf: (pid: number) => { readonly startTime: number; readonly state: string | null } | null,
): boolean | null {
  if (namespace === null || harness.pidNamespace !== namespace) return null;
  const stat = statOf(harness.pid);
  return stat !== null && stat.startTime === harness.startTime && stat.state !== "Z";
}

/** `meta` key of a worktree's recorded harness processes. */
export function harnessMetaKey(worktreeId: WorktreeId): string {
  return worktreeMetaKey("harnessProcess", worktreeId);
}

export const harnessProcessRow = defineRow({
  name: "harnessProcess",
  key: harnessMetaKey,
  parse: (stored): HarnessProcess | null => toHarness(stored) ?? null,
  stored: (value) => value,
  clear: "write",
  end: { clears: true },
  registration: {
    at: "closing",
    next: ({ delivery }) => delivery.harnessProcess?.() ?? CLEAR,
  },
  tell: { as: "outside", writer: "registration" },
});

/** Records the process `consumer` registered from; `null` forgets it. Call inside a transaction. */
export function recordHarness(
  store: Store,
  consumer: Consumer,
  harness: HarnessProcess | null,
): void {
  writeRow(store, consumer, harnessProcessRow, harness === null ? CLEAR : harness);
}

/** Every recorded harness process of `worktreeId`'s consumers, by slot name. */
export function recordedHarnesses(
  store: Store,
  worktreeId: WorktreeId,
): ReadonlyMap<string, HarnessProcess> {
  const harnesses = new Map<string, HarnessProcess>();
  for (const [name, value] of Object.entries(readAll(store, harnessMetaKey(worktreeId)))) {
    const harness = toHarness(value);
    if (harness !== undefined) harnesses.set(name, harness);
  }
  return harnesses;
}

/** The process `consumer` registered from; `null` when none was recorded. */
export function harnessOf(store: Store, consumer: Consumer): HarnessProcess | null {
  return readRow(store, consumer, harnessProcessRow);
}

export function sameHarness(a: HarnessProcess, b: HarnessProcess): boolean {
  return a.pid === b.pid && a.startTime === b.startTime && a.pidNamespace === b.pidNamespace;
}

/** A consumer's value in a `harnessProcess` row; `undefined` in a format this release does not know. */
export function toHarness(value: unknown): HarnessProcess | undefined {
  if (!isRecord(value)) return undefined;
  const { pid, startTime, pidNamespace } = value;
  return typeof pid === "number" &&
    typeof startTime === "number" &&
    typeof pidNamespace === "string"
    ? { pid, startTime, pidNamespace }
    : undefined;
}
