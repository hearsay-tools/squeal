import { existsSync } from "node:fs";
import { resultsAt } from "../commit/at-keys-checkout.js";
import { listingDone } from "../daemon/at-asks.js";
import { worktreeIdFor, worktreeIdOfRealPath } from "../fs/git-layout.js";
import { testFileId } from "../keys/reverse-index.js";
import { leaseWaitOf, readRemoteSummary, remoteDormant } from "../status/remote-status.js";
import type { CommitAskState, CommitSetup } from "../types/commit-ask.js";
import type { AbsolutePath, RelativePath, WorktreeId } from "../types/common.js";
import type { TestFileRef } from "../types/keys.js";
import type { Store } from "../types/store.js";
import type { TestFileKeyRecord } from "../types/store-records.js";
import type {
  CommitSideOutage,
  FileFacts,
  FileListing,
  KeptWhy,
  OtherKeyStored,
  ProjectSetupFailure,
  SetupCovers,
  SideFacts,
  SideRecord,
  SideSetup,
  StoredPolicy,
  UnlistedWhy,
} from "./facts.js";

/*
 * Spec 023 (card 3, row 023-98): the commit daemon adapter. Gathers every
 * fact a daemon reader reads from the shared store, the daemon's setup and
 * its asks, without dropping facts to force a precedence order: `decide`
 * owns the rule order.
 */

/**
 * The daemon's setup, asks and queue state that `daemonFacts` reads.
 * `CommitAsked` satisfies this structurally.
 */
export interface DaemonAsked {
  readonly root: AbsolutePath | null;
  readonly setup: CommitSetup | null;
  readonly asks: readonly CommitAskState[];
  readonly files: readonly TestFileRef[];
  readonly pending: ReadonlySet<string>;
  readonly problems: readonly string[];
  readonly groupOf: (ref: TestFileRef) => string;
  readonly openFailed?: string;
  readonly incomplete?: Readonly<Record<string, readonly RelativePath[]>>;
  readonly late?: boolean;
}

/** Remote-outage reader for an incomplete listing (`listingOutage` from `src/cli`). */
export type OutageOf = (
  main: Store,
  worktreeId: WorktreeId,
  keys: readonly TestFileKeyRecord[],
) => CommitSideOutage | null;

export interface DaemonFactsInput {
  readonly commit: string;
  readonly asked: DaemonAsked;
  /** The commit daemon's worktree id; derived from `asked.root` when omitted. */
  readonly treeId?: WorktreeId | null;
  /**
   * The commit daemon's early row snapshot, captured by the caller before any
   * async step (`status-at-commit-rows.ts:70-71`, review 0.1.685 B1). Supplies
   * each file's primary listing, key, records key and early `rowPending`.
   */
  readonly rows: readonly TestFileKeyRecord[];
  /** Whether the commit's tree holds a path. */
  readonly inCommit: (path: RelativePath) => boolean;
  /** Whether the call knows the change's selection (`--run` or wide `--wait` join). */
  readonly selection?: boolean;
  /** Remote-outage reader for an incomplete listing; omitted when the caller does not read outages. */
  readonly outageOf?: OutageOf;
  /** Which files a non-`changed` setup covers; defaults to `"files with no row"` in `decide`. */
  readonly setupCovers?: SetupCovers;
  /** Which stored results are readable; defaults to `"any"` in `decide`. */
  readonly stored?: StoredPolicy;
}

export interface DaemonFacts {
  readonly side: SideFacts;
  readonly file: (ref: TestFileRef) => FileFacts;
}

/**
 * Gather the side and per-file facts for a commit daemon reader from the
 * shared store, the daemon's setup and its asks. Call `file(ref)` while
 * `main` is still open.
 */
export function daemonFacts(main: Store | null, input: DaemonFactsInput): DaemonFacts {
  const { asked } = input;
  const treeId = treeIdOf(asked, input.treeId);
  const earlyById = new Map(input.rows.map((row) => [testFileId(row.testFile), row]));
  const lateRows = main === null || treeId === null ? [] : main.testFileKeys.list(treeId);
  const lateById = new Map(lateRows.map((row) => [testFileId(row.testFile), row]));
  const queued = new Set(asked.files.map(testFileId));
  const index: GatheredIndex = {
    earlyById,
    lateById,
    queued,
    refused: refusalMap(asked.asks, (ask) => ask.refused),
    ownOnly: refusalMap(asked.asks, (ask) => ask.ownOnly),
    ...readKnownStates(main, treeId, asked.files),
  };
  const unlisted =
    main === null || treeId === null
      ? undefined
      : unlistedOf(main, treeId, lateRows, asked.openFailed, input.outageOf);
  const side: SideFacts = {
    source: "daemon",
    commit: input.commit,
    setup: setupOf(asked),
    ...(input.setupCovers === undefined ? {} : { setupCovers: input.setupCovers }),
    ...(unlisted === undefined ? {} : { unlisted }),
    selection: input.selection === true && asked.asks.some((a) => a.phase === "queued"),
    ...(input.stored === undefined ? {} : { stored: input.stored }),
  };

  return { side, file: (ref) => fileFactsOf(main, treeId, input, index, ref) };
}

interface GatheredIndex {
  readonly earlyById: ReadonlyMap<string, TestFileKeyRecord>;
  readonly lateById: ReadonlyMap<string, TestFileKeyRecord>;
  readonly queued: ReadonlySet<string>;
  readonly refused: ReadonlyMap<string, string>;
  readonly ownOnly: ReadonlyMap<string, string>;
  readonly states: ReturnType<Store["knownStates"]["list"]>;
  readonly setups: ReadonlyMap<string, string>;
}

function fileFactsOf(
  main: Store | null,
  treeId: WorktreeId | null,
  input: DaemonFactsInput,
  index: GatheredIndex,
  ref: TestFileRef,
): FileFacts {
  const { asked } = input;
  const fileId = testFileId(ref);
  const earlyRow = index.earlyById.get(fileId);
  const lateRow = index.lateById.get(fileId);
  const isQueued = index.queued.has(fileId);
  const canReadLate = main !== null && treeId !== null;
  const daemonRefused = index.refused.get(fileId);
  const only = index.ownOnly.get(fileId);
  const records = recordsOf(main, treeId, ref, earlyRow);
  const pending = latePendingOf(canReadLate, isQueued, asked.pending.has(fileId), lateRow);
  const otherKey = otherKeyOf(main, isQueued, ref, earlyRow, lateRow);
  const projectSetup = isQueued ? projectSetupOf(index.setups, asked.groupOf, ref) : undefined;
  const kept = isQueued ? keptOf(index.states, ref) : undefined;
  const rowPending = earlyRow?.pending ?? undefined;
  return {
    inCommit: input.inCommit(ref.path),
    listing: listingOf(earlyRow),
    ...(daemonRefused === undefined ? {} : { daemonRefused }),
    ...(only === undefined ? {} : { ownOnly: only }),
    ...(records === undefined ? {} : { records }),
    ...(pending === undefined ? {} : { pending }),
    ...(otherKey === undefined ? {} : { otherKey }),
    ...(projectSetup === undefined ? {} : { projectSetup }),
    ...(kept === undefined ? {} : { kept }),
    ...(rowPending === undefined ? {} : { rowPending }),
    queued: isQueued,
    closure: closureOf(asked.incomplete, ref),
  };
}

function treeIdOf(asked: DaemonAsked, explicit: WorktreeId | null | undefined): WorktreeId | null {
  if (explicit !== undefined) return explicit;
  if (asked.root === null) return null;
  return existsSync(asked.root) ? worktreeIdFor(asked.root) : worktreeIdOfRealPath(asked.root);
}

function refusalMap(
  asks: readonly CommitAskState[],
  pick: (ask: CommitAskState) => CommitAskState["refused"],
): Map<string, string> {
  return new Map(asks.flatMap((ask) => pick(ask) ?? []).map((r) => [testFileId(r.ref), r.reason]));
}

function readKnownStates(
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

function listingOf(row: TestFileKeyRecord | undefined): FileListing {
  if (row === undefined) return { kind: "unlisted" };
  return row.key === null ? { kind: "unkeyed", at: "read" } : { kind: "keyed", key: row.key };
}

function recordsOf(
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

function latePendingOf(
  canReadLate: boolean,
  isQueued: boolean,
  queuePending: boolean,
  lateRow: TestFileKeyRecord | undefined,
): "queued" | "running" | undefined {
  if (!canReadLate || !isQueued) return undefined;
  return queuePending ? "queued" : (lateRow?.pending ?? undefined);
}

function otherKeyOf(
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

function setupOf(asked: DaemonAsked): SideSetup {
  const { setup } = asked;
  if (setup === null) {
    const first = asked.problems[0];
    if (first === undefined) return { phase: "unreached", why: { kind: "none" } };
    return {
      phase: "unreached",
      why:
        asked.late === true
          ? { kind: "problem", text: first, late: true }
          : { kind: "problem", text: first },
    };
  }
  switch (setup.phase) {
    case "ready":
      return { phase: "ready" };
    case "failed":
      return { phase: "failed", text: setup.text };
    case "changed":
      return { phase: "changed", changed: { path: setup.path, by: setup.by } };
    case "install":
    case "starting":
      return { phase: "installing" };
  }
}

function unlistedOf(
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

function projectSetupOf(
  setups: ReadonlyMap<string, string>,
  groupOf: (ref: TestFileRef) => string,
  ref: TestFileRef,
): ProjectSetupFailure | undefined {
  const text = setups.get(ref.project);
  return text === undefined ? undefined : { group: groupOf(ref), text };
}

function keptOf(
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

function closureOf(
  incomplete: Readonly<Record<string, readonly RelativePath[]>> | undefined,
  ref: TestFileRef,
): "complete" | "incomplete" | "unchecked" {
  const list = incomplete?.[ref.project];
  if (list === undefined) return "unchecked";
  return list.includes(ref.path) ? "incomplete" : "complete";
}
