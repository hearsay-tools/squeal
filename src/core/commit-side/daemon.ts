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
  const rows = main === null || treeId === null ? [] : main.testFileKeys.list(treeId);
  const byId = new Map(rows.map((row) => [testFileId(row.testFile), row]));
  const queued = new Set(asked.files.map(testFileId));
  const refused = refusalMap(asked.asks, (ask) => ask.refused);
  const ownOnly = refusalMap(asked.asks, (ask) => ask.ownOnly);
  const { states, setups } = readKnownStates(main, treeId, asked.files);
  const unlisted =
    main === null || treeId === null
      ? undefined
      : unlistedOf(main, treeId, rows, asked.openFailed, input.outageOf);
  const selection = input.selection === true && asked.asks.some((a) => a.phase === "queued");
  const side: SideFacts = {
    source: "daemon",
    commit: input.commit,
    setup: setupOf(asked),
    ...(input.setupCovers === undefined ? {} : { setupCovers: input.setupCovers }),
    ...(unlisted === undefined ? {} : { unlisted }),
    selection,
    ...(input.stored === undefined ? {} : { stored: input.stored }),
  };

  const file = (ref: TestFileRef): FileFacts =>
    fileFactsOf(main, treeId, input, { byId, queued, refused, ownOnly, states, setups }, ref);

  return { side, file };
}

interface GatheredIndex {
  readonly byId: ReadonlyMap<string, TestFileKeyRecord>;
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
  const row = index.byId.get(fileId);
  const listing = listingOf(row);
  const daemonRefused = index.refused.get(fileId);
  const only = index.ownOnly.get(fileId);
  const records = recordsOf(main, treeId, ref, row);
  const isQueued = index.queued.has(fileId);
  const pending = pendingOf(isQueued, asked.pending.has(fileId), row);
  const projectSetup = isQueued ? projectSetupOf(index.setups, asked.groupOf, ref) : undefined;
  const kept = isQueued ? keptOf(index.states, ref) : undefined;
  const closure = closureOf(asked.incomplete, ref);
  return {
    inCommit: input.inCommit(ref.path),
    listing,
    ...(daemonRefused === undefined ? {} : { daemonRefused }),
    ...(only === undefined ? {} : { ownOnly: only }),
    ...(records === undefined ? {} : { records }),
    ...(pending === undefined ? {} : { pending }),
    ...(projectSetup === undefined ? {} : { projectSetup }),
    ...(kept === undefined ? {} : { kept }),
    queued: isQueued,
    closure,
  };
}

function treeIdOf(asked: DaemonAsked, explicit: WorktreeId | null | undefined): WorktreeId | null {
  if (explicit !== undefined) return explicit;
  return asked.root === null ? null : worktreeIdOf(asked.root);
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
): {
  readonly states: ReturnType<Store["knownStates"]["list"]>;
  readonly setups: Map<string, string>;
} {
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
  if (row.key === null) return { kind: "unkeyed", at: "read" };
  return { kind: "keyed", key: row.key };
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

function pendingOf(
  isQueued: boolean,
  queuePending: boolean,
  row: TestFileKeyRecord | undefined,
): "queued" | "running" | undefined {
  if (isQueued && queuePending) return "queued";
  return row?.pending ?? undefined;
}

function worktreeIdOf(root: AbsolutePath): WorktreeId {
  return existsSync(root) ? worktreeIdFor(root) : worktreeIdOfRealPath(root);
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
  if (text === undefined) return undefined;
  return { group: groupOf(ref), text };
}

function keptOf(
  states: ReturnType<Store["knownStates"]["list"]>,
  ref: TestFileRef,
): KeptWhy | undefined {
  const own = states.find(
    (s) => s.check.testPath === ref.path && s.check.project === ref.project && s.summary !== null,
  );
  if (own?.validity === "unknown" && own.summary !== null) {
    return { kind: "summary", summary: own.summary };
  }
  return undefined;
}

function closureOf(
  incomplete: Readonly<Record<string, readonly RelativePath[]>> | undefined,
  ref: TestFileRef,
): "complete" | "incomplete" | "unchecked" {
  const list = incomplete?.[ref.project];
  if (list === undefined) return "unchecked";
  return list.includes(ref.path) ? "incomplete" : "complete";
}
