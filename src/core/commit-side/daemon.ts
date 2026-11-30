import { testFileId } from "../keys/reverse-index.js";
import type { CommitAskState, CommitSetup } from "../types/commit-ask.js";
import type { AbsolutePath, RelativePath, WorktreeId } from "../types/common.js";
import type { TestFileRef } from "../types/keys.js";
import type { Store } from "../types/store.js";
import type { TestFileKeyRecord } from "../types/store-records.js";
import {
  isClosureNotStored,
  keptOf,
  type OutageOf,
  otherKeyOf,
  readKnownStates,
  recordsOf,
  treeIdOf,
  unlistedOf,
} from "./daemon-store.js";
import type {
  FileAskError,
  FileFacts,
  FileListing,
  ProjectSetupFailure,
  SetupCovers,
  SideFacts,
  SideRecord,
  SideSetup,
  StoredPolicy,
} from "./facts.js";

/*
 * Spec 023 (card 3, rows 023-98, 023-100): the commit daemon adapter.
 * Gathers every fact a daemon reader reads from the shared store, the
 * daemon's setup and its asks, without dropping facts to force a
 * precedence order: `decide` owns the rule order.
 */

export type { OutageOf };

/** The daemon's setup, asks and queue state (`CommitAsked` satisfies this structurally). */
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

export interface DaemonFactsInput {
  readonly commit: string;
  readonly asked: DaemonAsked;
  readonly treeId?: WorktreeId | null;
  /** Primary row snapshot captured by the caller at its read moment. */
  readonly rows: readonly TestFileKeyRecord[];
  readonly inCommit: (path: RelativePath) => boolean;
  readonly selection?: boolean;
  readonly outageOf?: OutageOf;
  readonly setupCovers?: SetupCovers;
  readonly stored?: StoredPolicy;
  /** Explicit setup when the caller already mapped a `SideSetup` (budget, read/tree failure). */
  readonly setup?: SideSetup;
  /** Where a `key: null` row was observed; defaults to `"read"`. */
  readonly unkeyedAt?: "open" | "read";
  /** Queried files were listed at open, so a missing row is `{ kind: "unlisted", wasListed: true }`. */
  readonly wasListed?: boolean;
  /** Files lacking a stored closure for their key (`testFileId` set) or `"store"` to check `main`. */
  readonly closureNotStored?: ReadonlySet<string> | "store";
  /** Pre-captured per-file records (`testFileId` map) from an earlier snapshot. */
  readonly records?: ReadonlyMap<string, readonly SideRecord[]>;
  /** Call's own D4.9 needs check (`testFileId` -> path git does not hold). */
  readonly needs?: ReadonlyMap<string, RelativePath>;
  /** Terminal pre-ask budget for every file of this read. */
  readonly terminalBudget?: boolean;
  /** Terminal ask failure/refusal/not-kept for every file of this read. */
  readonly terminalAsk?: FileAskError;
  /**
   * Post-wait gathering mode: omitted uses two-snapshot status facts (late rows,
   * `knownStates`, `otherKey`, `rowPending`); `false` is an open/listing read with
   * no post-wait facts; `true` is a post-wait read (`pending` from ask/row, `kept` no result).
   */
  readonly waited?: boolean;
}

export interface DaemonFacts {
  readonly side: SideFacts;
  readonly file: (ref: TestFileRef) => FileFacts;
}

/** Gather side and per-file facts for a commit daemon reader. Call `file(ref)` while `main` is open. */
export function daemonFacts(main: Store | null, input: DaemonFactsInput): DaemonFacts {
  const { asked, waited } = input;
  const treeId = treeIdOf(asked.root, input.treeId);
  const earlyById = new Map(input.rows.map((row) => [testFileId(row.testFile), row]));
  const readUnlisted = waited !== true && main !== null && treeId !== null;
  const lateRows = readUnlisted ? main.testFileKeys.list(treeId) : [];
  const lateById =
    waited === undefined
      ? new Map(lateRows.map((row) => [testFileId(row.testFile), row]))
      : new Map<string, TestFileKeyRecord>();
  const queued = new Set(asked.files.map(testFileId));
  const known =
    waited === undefined
      ? readKnownStates(main, treeId, asked.files)
      : { states: [], setups: new Map<string, string>() };
  const index: GatheredIndex = {
    earlyById,
    lateById,
    queued,
    refused: refusalMap(asked.asks, (ask) => ask.refused),
    ownOnly: refusalMap(asked.asks, (ask) => ask.ownOnly),
    askNotQueued: asked.asks.some((a) => a.phase !== "queued"),
    ...known,
  };
  const unlisted = readUnlisted
    ? unlistedOf(main, treeId, lateRows, asked.openFailed, input.outageOf)
    : undefined;
  const side: SideFacts = {
    source: "daemon",
    commit: input.commit,
    setup: input.setup ?? setupOf(asked),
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
  readonly askNotQueued: boolean;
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
  const { asked, waited } = input;
  const fileId = testFileId(ref);
  const earlyRow = index.earlyById.get(fileId);
  const lateRow = index.lateById.get(fileId);
  const isQueued = index.queued.has(fileId);
  const daemonRefused = index.refused.get(fileId);
  const only = index.ownOnly.get(fileId);
  const needs = input.needs?.get(fileId);
  const closureMissing = isClosureNotStored(
    main,
    treeId,
    input.closureNotStored,
    ref,
    fileId,
    earlyRow,
  );
  const records =
    input.records !== undefined
      ? earlyRow?.key != null
        ? (input.records.get(fileId) ?? [])
        : undefined
      : recordsOf(main, treeId, ref, earlyRow);
  const post = postWaitFacts(
    main,
    treeId,
    asked,
    index,
    waited,
    isQueued,
    ref,
    fileId,
    earlyRow,
    lateRow,
  );
  return {
    inCommit: input.inCommit(ref.path),
    listing: listingOf(earlyRow, input.unkeyedAt ?? "read", input.wasListed === true),
    ...(closureMissing ? { closureNotStored: true } : {}),
    ...(needs === undefined ? {} : { needs }),
    ...(daemonRefused === undefined ? {} : { daemonRefused }),
    ...(only === undefined ? {} : { ownOnly: only }),
    ...(records === undefined ? {} : { records }),
    ...(input.terminalBudget === true ? { terminalBudget: true } : {}),
    ...(input.terminalAsk === undefined ? {} : { terminalAsk: input.terminalAsk }),
    ...post,
    queued: isQueued,
    closure: closureOf(asked.incomplete, ref),
  };
}

function postWaitFacts(
  main: Store | null,
  treeId: WorktreeId | null,
  asked: DaemonAsked,
  index: GatheredIndex,
  waited: boolean | undefined,
  isQueued: boolean,
  ref: TestFileRef,
  fileId: string,
  earlyRow: TestFileKeyRecord | undefined,
  lateRow: TestFileKeyRecord | undefined,
): Pick<FileFacts, "pending" | "otherKey" | "projectSetup" | "kept" | "rowPending"> {
  if (waited === false) return {};
  if (waited === true) {
    const pending = index.askNotQueued ? "queued" : (earlyRow?.pending ?? undefined);
    const kept =
      earlyRow?.key != null ? ({ kind: "no result", key: earlyRow.key } as const) : undefined;
    return {
      ...(pending === undefined ? {} : { pending }),
      ...(kept === undefined ? {} : { kept }),
    };
  }
  const canReadLate = main !== null && treeId !== null;
  const pending = latePendingOf(canReadLate, isQueued, asked.pending.has(fileId), lateRow);
  const otherKey = otherKeyOf(main, isQueued, ref, earlyRow, lateRow);
  const projectSetup = isQueued ? projectSetupOf(index.setups, asked.groupOf, ref) : undefined;
  const kept = isQueued ? keptOf(index.states, ref) : undefined;
  const rowPending = earlyRow?.pending ?? undefined;
  return {
    ...(pending === undefined ? {} : { pending }),
    ...(otherKey === undefined ? {} : { otherKey }),
    ...(projectSetup === undefined ? {} : { projectSetup }),
    ...(kept === undefined ? {} : { kept }),
    ...(rowPending === undefined ? {} : { rowPending }),
  };
}

function refusalMap(
  asks: readonly CommitAskState[],
  pick: (ask: CommitAskState) => CommitAskState["refused"],
): Map<string, string> {
  return new Map(asks.flatMap((ask) => pick(ask) ?? []).map((r) => [testFileId(r.ref), r.reason]));
}

function listingOf(
  row: TestFileKeyRecord | undefined,
  unkeyedAt: "open" | "read",
  wasListed: boolean,
): FileListing {
  if (row === undefined)
    return wasListed ? { kind: "unlisted", wasListed: true } : { kind: "unlisted" };
  return row.key === null ? { kind: "unkeyed", at: unkeyedAt } : { kind: "keyed", key: row.key };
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

function projectSetupOf(
  setups: ReadonlyMap<string, string>,
  groupOf: (ref: TestFileRef) => string,
  ref: TestFileRef,
): ProjectSetupFailure | undefined {
  const text = setups.get(ref.project);
  return text === undefined ? undefined : { group: groupOf(ref), text };
}

function closureOf(
  incomplete: Readonly<Record<string, readonly RelativePath[]>> | undefined,
  ref: TestFileRef,
): "complete" | "incomplete" | "unchecked" {
  const list = incomplete?.[ref.project];
  if (list === undefined) return "unchecked";
  return list.includes(ref.path) ? "incomplete" : "complete";
}
