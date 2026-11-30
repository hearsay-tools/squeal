import { existsSync } from "node:fs";
import { type KeyedFile, resultsAt } from "../commit/at-keys-checkout.js";
import { listingDone } from "../daemon/at-asks.js";
import { compare } from "../fs/compare.js";
import { worktreeIdFor, worktreeIdOfRealPath } from "../fs/git-layout.js";
import { testFileId } from "../keys/reverse-index.js";
import { leaseWaitOf, readRemoteSummary, remoteDormant } from "../status/remote-status.js";
import type { CommitAskState } from "../types/commit-ask.js";
import type { AbsolutePath, RelativePath, WorktreeId } from "../types/common.js";
import type { TestFileRef } from "../types/keys.js";
import type { Store } from "../types/store.js";
import type { TestFileKeyRecord } from "../types/store-records.js";
import type {
  CommitSideOutage,
  FileListing,
  KeptWhy,
  OtherKeyStored,
  SideRecord,
  UnlistedWhy,
} from "./facts.js";

/*
 * Spec 023 (card 3, rows 023-98, 023-100): shared store-reading and
 * row-indexing helpers for the commit daemon adapter (`daemon.ts` and
 * `daemon-proof.ts`).
 */

/** Remote-outage reader for an incomplete listing (`listingOutage` from `src/cli`). */
export type OutageOf = (
  main: Store,
  worktreeId: WorktreeId,
  keys: readonly TestFileKeyRecord[],
) => CommitSideOutage | null;

/** Open-time snapshot of the named files a commit daemon lists in the shared store. */
export interface DaemonListing {
  readonly rows: readonly TestFileKeyRecord[];
  readonly keyed: readonly KeyedFile[];
  readonly closureNotStored: ReadonlySet<string>;
  readonly records: ReadonlyMap<string, readonly SideRecord[]>;
  readonly done: boolean;
}

/**
 * D7.6: read the named files the commit daemon lists in `main`, each at its
 * live key with the results stored there and its stored closure when it holds
 * for the key (written by the daemon, or its writer's current key matches,
 * task 001-94).
 */
export function daemonListing(
  main: Store | null,
  treeId: WorktreeId,
  named: ReadonlySet<RelativePath>,
): DaemonListing {
  const closureNotStored = new Set<string>();
  const records = new Map<string, readonly SideRecord[]>();
  const keyed: KeyedFile[] = [];
  if (main === null) return { rows: [], keyed, closureNotStored, records, done: true };
  const rows = main.testFileKeys.list(treeId).filter((row) => named.has(row.testFile.path));
  for (const row of rows) {
    const ref = row.testFile;
    const id = testFileId(ref);
    if (row.key === null) {
      keyed.push({ ref, at: { notDetermined: { reason: "unlisted", detail: "" } } });
      continue;
    }
    const loads = loadsOf(main, ref, row.key, treeId);
    if (loads === null) {
      closureNotStored.add(id);
      keyed.push({ ref, at: { notDetermined: { reason: "unlisted", detail: "" } } });
      continue;
    }
    const stored = resultsAt(main, ref, row.key);
    records.set(
      id,
      stored.map((record) => ({ record, byTree: record.provenance.worktreeId === treeId })),
    );
    keyed.push({ ref, at: { key: row.key, stored, loads } });
  }
  return { rows, keyed, closureNotStored, records, done: listingDone(main, treeId) };
}

/** The stored closure's paths when it holds for `key` in worktree `id`; `null` otherwise. */
export function loadsOf(
  main: Store,
  ref: TestFileRef,
  key: NonNullable<TestFileKeyRecord["key"]>,
  id: WorktreeId,
): RelativePath[] | null {
  const record = main.testFiles.get(ref);
  if (record === null) return null;
  if (record.updatedBy !== id) {
    const [theirs] = main.testFileKeys.list(record.updatedBy, [ref]);
    if (theirs?.key !== key) return null;
  }
  return [...record.closure.paths].sort(compare);
}

export function listingOf(
  row: TestFileKeyRecord | undefined,
  unkeyedAt: "open" | "read",
  wasListed: boolean,
): FileListing {
  if (row === undefined) {
    return wasListed ? { kind: "unlisted", wasListed: true } : { kind: "unlisted" };
  }
  return row.key === null ? { kind: "unkeyed", at: unkeyedAt } : { kind: "keyed", key: row.key };
}

export function refusalMap(
  asks: readonly CommitAskState[],
  pick: (ask: CommitAskState) => CommitAskState["refused"],
): Map<string, string> {
  return new Map(asks.flatMap((ask) => pick(ask) ?? []).map((r) => [testFileId(r.ref), r.reason]));
}

export function readKnownStates(
  main: Store | null,
  treeId: WorktreeId | null,
  files: readonly TestFileRef[],
) {
  const setups = new Map<string, string>();
  if (main === null || treeId === null || files.length === 0) return { states: [], setups };
  const states = main.knownStates.list(treeId, files);
  for (const s of main.knownStates.list(treeId)) {
    if (s.check.kind === "setup" && s.outcome === "fail") {
      setups.set(s.check.project, s.summary ?? "no text");
    }
  }
  return { states, setups };
}

export function recordsOf(
  main: Store | null,
  treeId: WorktreeId | null,
  ref: TestFileRef,
  row: TestFileKeyRecord | undefined,
): readonly SideRecord[] | undefined {
  if (row === undefined || row.key === null) return undefined;
  const all = main === null ? [] : resultsAt(main, ref, row.key);
  return all.map((record) => ({
    record,
    byTree: treeId !== null && record.provenance.worktreeId === treeId,
  }));
}

export function otherKeyOf(
  main: Store | null,
  isQueued: boolean,
  ref: TestFileRef,
  earlyRow: TestFileKeyRecord | undefined,
  lateRow: TestFileKeyRecord | undefined,
): OtherKeyStored | undefined {
  if (!isQueued || main === null) return undefined;
  const asked = earlyRow?.key;
  const stored = lateRow?.key;
  if (asked == null || stored == null || stored === asked) return undefined;
  return resultsAt(main, ref, stored).length > 0 ? { stored, asked } : undefined;
}

export function unlistedOf(
  main: Store,
  id: WorktreeId,
  rows: readonly TestFileKeyRecord[],
  openFailed: string | undefined,
  outageOf: OutageOf | undefined,
): UnlistedWhy | undefined {
  if (listingDone(main, id)) return undefined;
  if (openFailed !== undefined) return { kind: "open failed", detail: openFailed };
  const summary = readRemoteSummary(main, id);
  if (remoteDormant(summary)) return { kind: "dormant", pools: leaseWaitOf(summary) };
  const outage = outageOf?.(main, id, rows) ?? null;
  if (outage === null) return undefined;
  const root = main.worktrees.get(id)?.root;
  return root === undefined ? { kind: "outage", outage } : { kind: "outage", outage, root };
}

export function keptOf(
  states: ReturnType<Store["knownStates"]["list"]>,
  ref: TestFileRef,
): KeptWhy | undefined {
  const own = states.find(
    (s) => s.check.testPath === ref.path && s.check.project === ref.project && s.summary !== null,
  );
  return own?.validity === "unknown" && own.summary !== null
    ? { kind: "summary", summary: own.summary }
    : undefined;
}

export function treeIdOf(
  root: AbsolutePath | null,
  explicit: WorktreeId | null | undefined,
): WorktreeId | null {
  if (explicit !== undefined) return explicit;
  if (root === null) return null;
  return existsSync(root) ? worktreeIdFor(root) : worktreeIdOfRealPath(root);
}
