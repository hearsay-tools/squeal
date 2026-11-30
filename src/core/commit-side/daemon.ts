import { testFileId } from "../keys/reverse-index.js";
import type { CommitAskState, CommitSetup } from "../types/commit-ask.js";
import type { AbsolutePath, RelativePath, WorktreeId } from "../types/common.js";
import type { TestFileRef } from "../types/keys.js";
import type { Store } from "../types/store.js";
import type { TestFileKeyRecord } from "../types/store-records.js";
import {
  keptOf,
  listingOf,
  type OutageOf,
  otherKeyOf,
  readKnownStates,
  recordsOf,
  refusalMap,
  treeIdOf,
  unlistedOf,
} from "./daemon-store.js";
import type {
  FileFacts,
  ProjectSetupFailure,
  SetupCovers,
  SideFacts,
  SideSetup,
  StoredPolicy,
} from "./facts.js";

/*
 * Spec 023 (card 3, row 023-98): the commit daemon adapter for `status --at`.
 * Gathers every fact `rowsSide` reads from the shared store (early `rows` plus
 * later store rows and `knownStates`), the daemon's setup and its asks, without
 * dropping facts to force a precedence order: `decide` owns the rule order.
 */

export type { OutageOf };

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
 * Gather the side and per-file facts for `status --at` from the shared store,
 * the daemon's setup and its asks. Call `file(ref)` while `main` is still open.
 */
export function daemonFacts(main: Store | null, input: DaemonFactsInput): DaemonFacts {
  const { asked } = input;
  const treeId = treeIdOf(asked.root, input.treeId);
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
    listing: listingOf(earlyRow, "read", false),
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
