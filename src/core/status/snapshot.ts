import { readPolicy } from "../daemon/policy.js";
import { vitestDetected } from "../daemon/runner.js";
import { withTestFileFrames } from "../delivery/attribution.js";
import type { ShellSession } from "../delivery/code-since.js";
import { resolveCommonDir, worktreeIdFor } from "../fs/git-layout.js";
import { CLOSURE_METHOD } from "../keys/closure.js";
import { testFileId } from "../keys/reverse-index.js";
import { pinnedNode } from "../node-pin.js";
import { readPresence } from "../presence/decide.js";
import { statusView } from "../presence/views.js";
import { hostLoad } from "../retry/load.js";
import { pendingRetriesOf } from "../retry/pending.js";
import { withRecorded } from "../retry/recorded.js";
import { readCheckpointProgress } from "../scheduler/checkpoint-progress.js";
import { phasesOf, type WorktreeStates } from "../state/file-class.js";
import { headerWith } from "../state/header.js";
import { headerPartOf } from "../state/header-part.js";
import { META_STORE_RECOVERED } from "../store/open.js";
import { importCountsByFile, readWorktreeStates } from "../store/status-reads.js";
import { readTransaction } from "../store/store.js";
import {
  type AbsolutePath,
  type EpochMs,
  PAYLOAD_SCHEMA_VERSION,
  type WorktreeId,
} from "../types/common.js";
import type { LoadNow } from "../types/standing.js";
import type {
  CheckBreakdown,
  CheckpointInProgress,
  DaemonLiveness,
  ImportsDetail,
  InheritedSource,
  PendingByPhase,
  StatusBuilder,
  StatusResult,
  StatusSnapshot,
} from "../types/status.js";
import type { Store } from "../types/store.js";
import type { RunRecord, TestFileKeyRecord, WorktreeRecord } from "../types/store-records.js";
import type { WorktreeReads } from "../types/verdict.js";
import { knownFailureCounts } from "./checks.js";
import { codeStatusOf } from "./code-status.js";
import { configProblemsOf, withConfigProblems } from "./config-problems.js";
import { containersOf } from "./container-status.js";
import { readStatusFocused } from "./focused.js";
import { readHolds } from "./holds.js";
import { statusIdentity } from "./identity.js";
import { ignoredConfigOf, liveDaemonVersion } from "./ignored-config.js";
import { readImportsOf } from "./imports.js";
import { lintStatusOf } from "./lint-status.js";
import { sharedOf } from "./node-mismatch.js";
import { type StatusStoreOptions, unavailable, withStatusStore } from "./open.js";
import { openRuns } from "./open-runs.js";
import { outstandingOf } from "./outstanding.js";
import { pendingPhasesOf, pendingTestFilesOf } from "./phase-files.js";
import { listingFailedOf, readStatusDaemonNotes, remoteOf } from "./remote-status.js";
import { runtimeFilesStatus } from "./runtime-files.js";
import { slowSlotOf } from "./slot-holders.js";
import { squealMismatchOf } from "./squeal-mismatch.js";
import { once } from "./standing-facts.js";
import { unknownTestFilesOf } from "./unknown-files.js";

export interface StatusOptions extends StatusStoreOptions {
  readonly now?: () => EpochMs;
  /** The host's load, for a retry's and a timed-out file's text; `hostLoad` by default. */
  readonly load?: () => LoadNow;
  /** Spec 015 D6: the shell's session, which "since this session started" counts from. Default none. */
  readonly shell?: ShellSession;
  /** Row 018-84: how much of D5's imports the read reads; `newest`, the default text's, by default. */
  readonly imports?: ImportsDetail;
}

/**
 * `squeal status` for the worktree containing `cwd`. Reads the store
 * directly and needs no daemon (spec 001 D7).
 */
export function readStatus(cwd: AbsolutePath, options: StatusOptions = {}): StatusResult {
  const now = options.now ?? Date.now;
  const result = withStatusStore(cwd, options, ({ store, root }) =>
    buildSnapshot(store, root, now(), {
      ...(options.load === undefined ? {} : { load: options.load }),
      ...(options.shell === undefined ? {} : { shell: options.shell }),
      imports: options.imports ?? "newest",
    }),
  );
  return withConfigProblems(result, cwd);
}

/**
 * Row 018-84: the worktree's daemon as status reads it (`StatusSnapshot.daemon`),
 * without the rest of the snapshot; `null` when the store cannot answer.
 */
export function readDaemonLiveness(
  cwd: AbsolutePath,
  options: StatusStoreOptions & { readonly now?: () => EpochMs } = {},
): DaemonLiveness | null {
  const now = options.now ?? Date.now;
  const read = withStatusStore(cwd, options, ({ store, root }) => {
    const id = worktreeIdFor(root);
    return { daemon: daemonOf(store, id, root, now(), store.worktrees.get(id)) };
  });
  return "daemon" in read ? read.daemon : null;
}

/**
 * Row 018-84 (spec 018 D5 as amended 2026-12-07): the imports a status read
 * reads: every one with `--full`; else the newest without paths, for the
 * default text's line and D19's, and none with them.
 */
export function importsDetail(full: boolean, named: boolean): ImportsDetail {
  if (full) return "all";
  return named ? "none" : "newest";
}

/** How `buildSnapshot` reads beyond the store and the moment. */
export interface SnapshotReads {
  /** The host's load; `hostLoad` by default. */
  readonly load?: () => LoadNow;
  /** Spec 015 D6: the shell's session. Default none. */
  readonly shell?: ShellSession | null;
  /** Row 018-84: how much of D5's imports to read; `all` by default. */
  readonly imports?: ImportsDetail;
}

export interface StatusBuilderOptions {
  readonly now?: () => EpochMs;
}

/**
 * The store-backed `StatusBuilder`. Resolves the worktree root through the
 * `worktrees` table; a worktree with no row is `not-registered`.
 */
export function createStatusBuilder(
  store: Store,
  options: StatusBuilderOptions = {},
): StatusBuilder {
  const now = options.now ?? Date.now;
  return {
    build(worktreeId) {
      return readTransaction(store, () => {
        const worktree = store.worktrees.get(worktreeId);
        if (worktree === null) {
          return unavailable(
            "not-registered",
            `worktree ${worktreeId} is not registered in the store`,
          );
        }
        return snapshot(store, worktreeId, worktree.root, now(), {}).snapshot;
      });
    },
  };
}

/** The D7 snapshot of the worktree at `root` from an open store, read in one read transaction. */
export function buildSnapshot(
  store: Store,
  root: AbsolutePath,
  now: EpochMs,
  how: SnapshotReads = {},
): StatusSnapshot {
  return buildSnapshotWithReads(store, root, now, how).snapshot;
}

/**
 * Row 011-411 (gh-250): `buildSnapshot`, and the worktree's rows it read, so
 * a named answer's verdict and files (`readingOf`, `readNamedFiles`) read
 * no state again.
 */
export function buildSnapshotWithReads(
  store: Store,
  root: AbsolutePath,
  now: EpochMs,
  how: SnapshotReads = {},
): { readonly snapshot: StatusSnapshot; readonly reads: WorktreeReads } {
  return readTransaction(store, () => snapshot(store, worktreeIdFor(root), root, now, how));
}

/** Row 011-293: daemon presence as status and its JSON payload say it, from the worktree's row. */
function daemonOf(
  store: Store,
  worktreeId: WorktreeId,
  root: AbsolutePath,
  now: EpochMs,
  worktree: WorktreeRecord | null,
): DaemonLiveness {
  // Row 005-108: a worktree with no row yet finds its daemon's start by its lock.
  const rowless = worktree === null ? (resolveCommonDir(root) ?? undefined) : undefined;
  return statusView(readPresence(store, worktreeId, now, worktree, rowless));
}

function snapshot(
  store: Store,
  worktreeId: WorktreeId,
  root: AbsolutePath,
  now: EpochMs,
  { load: hostLoadNow = hostLoad, shell = null, imports = "all" }: SnapshotReads,
): { readonly snapshot: StatusSnapshot; readonly reads: WorktreeReads } {
  const worktree = store.worktrees.get(worktreeId);
  const revision = store.revisions.latest(worktreeId);
  // Spec 025 D11 (row 025-11): the states counted by SQL, never a `KnownState` per check.
  const states = readWorktreeStates(store, worktreeId);
  const keys = store.testFileKeys.list(worktreeId);
  const runtime = runtimeFilesStatus(store, worktreeId, root);

  const notes: string[] = [];
  if (worktree === null) {
    notes.push("this worktree is not registered in the store; no daemon has run here");
  }
  if (revision === null) notes.push("no revision recorded for this worktree yet");
  const recovered = recoveryNote(store.meta.get(META_STORE_RECOVERED));
  if (recovered !== null) notes.push(recovered);

  const daemon = daemonOf(store, worktreeId, root, now, worktree);
  const runs = openRuns(store, worktree, daemon);
  const held = openFiles(runs);
  // Row 011-73 (C6, C9): the holds on its validation, which the queued files wait for.
  const holds = readHolds(store, worktree, daemon, now);
  // Row 011-426: the files the header counts on request, listed and broken down apart. Review
  // 0.1.650 S1: read once, as the header reads them (`headerWith`), and kept for the lists.
  let onRequest: ReadonlySet<string> = new Set();
  const header = headerWith(store, worktreeId, keys, (policy, asked) => {
    onRequest = asked;
    return headerPartOf(states, keys, policy, undefined, held, asked);
  });
  // Task 001-404: each failure says how old its run is and the load it ran under.
  const knownFailures = withTestFileFrames(
    store,
    worktreeId,
    // Every failure is notable (`WorktreeStates.notable`), in `knownStates.list` order.
    withRecorded(store, worktreeId, states.notable, header.revision),
  );
  const load = once(hostLoadNow);
  const retries = pendingRetriesOf(store, keys, load, runs);
  const checkpoint = openCheckpoint(store, worktreeId, daemon);
  const at = worktree?.root ?? root;
  const phases = pendingPhasesOf(states, keys, held);
  // Row 011-146 (C6 as amended 2026-10-23): focused runs, never counted, each with its file's phase.
  const focused = readStatusFocused(store, worktreeId, phases);
  // Row 011-58 (gh-58): who holds the slow slot, while the daemon waits for it.
  const slowSlot = slowSlotOf(store, worktreeId, at, header, daemon.state === "alive", now);
  // Row 011-29: the groups `Outstanding:` prints, from the rows read above.
  const outstanding = outstandingOf(
    store,
    worktreeId,
    at,
    {
      states,
      keys,
      header,
      runs,
      daemon,
      holds,
      slowSlot: slowSlot ?? null,
      ...retries,
      ...checkpoint,
    },
    now,
    load,
  );

  const daemonNotes = readStatusDaemonNotes(store, worktreeId);
  const snapshot: StatusSnapshot = {
    schemaVersion: PAYLOAD_SCHEMA_VERSION,
    available: true,
    worktreeId,
    worktreeRoot: worktree?.root ?? root,
    ...header,
    ...statusIdentity(root, revision, header.commit, daemon),
    daemon,
    ...(holds.length === 0 ? {} : { holds }),
    knownFailures,
    knownFailureCounts: knownFailureCounts(knownFailures),
    inherited: inheritedSources(store, states),
    ...importsOf(store, worktreeId, keys, at, imports),
    breakdown: breakdown(states, keys, held, onRequest),
    closureMethod: CLOSURE_METHOD,
    storeSchemaVersion: store.schemaVersion,
    notes,
    daemonNotes,
    // Row 026-20 (D12.1, lessons D1): the remote's line, and why the listing failed.
    ...remoteOf(store, worktreeId),
    // Spec 027 D7.3 (row 027-06): each container target's state and key mode.
    ...containersOf(store, worktreeId),
    ...listingFailedOf(daemonNotes, header, daemon),
    ...checkpoint,
    ...vitestExcluded(at),
    ...configProblemsOf(at),
    // Row 011-275 (gh-120): beside the live daemon's version, the keys a runtime here leaves out.
    ...ignoredConfigOf(at, liveDaemonVersion(worktree, daemon)),
    ...(runtime === undefined ? {} : { runtimeFiles: runtime }),
    ...retries,
    ...unknownTestFilesOf(store, worktreeId, states, keys, at, now),
    ...(daemon.state === "alive" ? { runsOpen: runs.length } : {}),
    outstanding,
    pendingTestFiles: pendingTestFilesOf(phases, onRequest),
    ...(slowSlot === undefined ? {} : { slowSlot }),
    ...(focused.length === 0 ? {} : { focused }),
    ...codeStatusOf(
      store,
      worktreeId,
      { root: at, commonDir: () => worktree?.commonDir ?? resolveCommonDir(at) },
      shell,
    ),
    // Spec 017 D8: after the code's, from the lint store.
    ...lintStatusOf(
      store,
      worktreeId,
      { root: at, commonDir: () => worktree?.commonDir ?? resolveCommonDir(at) },
      shell,
    ),
  };
  const reads = { states, keys, header, runs, holds, slowSlot: slowSlot ?? null };
  return { snapshot, reads };
}

/**
 * Task 001-349: the Vitest projects the policy at `root` excludes, by the
 * daemon's rule for building Vitest (spec 003 D7);
 * task 004-81: its `vitest.exclude` globs alike.
 */
export function vitestExcluded(root: AbsolutePath): {
  vitestExcluded?: readonly string[];
  vitestExcludedFiles?: readonly string[];
} {
  const policy = readPolicy(root);
  const { excludeProjects: names, exclude: globs } = policy.vitest;
  if (names.length + globs.length === 0) return {};
  if (policy.nodeTest.length > 0 && !vitestDetected(root)) return {};
  return {
    ...(names.length === 0 ? {} : { vitestExcluded: names }),
    ...(globs.length === 0 ? {} : { vitestExcludedFiles: globs }),
  };
}

/**
 * Task 001-217: the checkpoint in progress, while a daemon validates and its
 * row is open; task 001-219: the one a stopped daemon owes, while none
 * validates. A row a killed daemon left open is neither.
 */
export function openCheckpoint(
  store: Store,
  worktreeId: WorktreeId,
  daemon: DaemonLiveness,
): { checkpoint?: CheckpointInProgress } {
  const progress = readCheckpointProgress(store, worktreeId);
  if (progress === null) return {};
  const { owed, ...rest } = progress;
  if (owed !== undefined) {
    // A daemon running again took it up, or is about to; its own progress says which.
    if (daemon.state === "alive") return {};
    return { checkpoint: { ...rest, owed: true } };
  }
  if (daemon.state !== "alive" || store.checkpoints.get(progress.id)?.end !== null) return {};
  return { checkpoint: { ...rest, owed: false } };
}

/**
 * Spec 018 D5: the imports with a test file this worktree lists; nothing
 * when none has. D19: with `shared.ref` set, the Node the newest one needs;
 * D21: and CI's export refused for another key format.
 *
 * Row 018-84 (D5 as amended 2026-12-07): `detail` says how many are read
 * (`ImportsDetail`). `newest` reads every import only when `shared.ref` is
 * set and the newest one's Node differs, since D19's line counts the imports
 * that differ only in Node, and keeps the newest alone (`newestImport`);
 * `none` reads no import table, so D19 names no Node.
 */
export function importsOf(
  store: Store,
  worktreeId: WorktreeId,
  keys: readonly TestFileKeyRecord[],
  root: AbsolutePath,
  detail: ImportsDetail,
): Pick<StatusSnapshot, "imports" | "newestImport" | "shared"> {
  const ref = readPolicy(root).shared.ref;
  const read = (newest: boolean) =>
    readImportsOf(store, worktreeId, keys, () => importCountsByFile(store, worktreeId), newest);
  const newest = detail === "newest" ? read(true) : [];
  const nodeOfNewest = ref !== null && newest[0]?.node !== undefined;
  const imports = detail === "all" || nodeOfNewest ? read(false) : newest;
  const [first] = imports;
  const listed =
    first === undefined ? {} : detail === "all" ? { imports } : { newestImport: first };
  const { shared } = sharedOf(ref, imports, () => pinnedNode(root));
  return {
    ...listed,
    ...(shared === undefined
      ? {}
      : { shared: { ...shared, ...squealMismatchOf(store, worktreeId) } }),
  };
}

/**
 * Current inherited results grouped by source worktree and commit, largest
 * group first; a global setup's among them, though the header's count
 * leaves them out.
 */
export function inheritedSources(
  store: Store,
  states: WorktreeStates,
): StatusSnapshot["inherited"] {
  const groups = new Map<
    string,
    { worktreeId: WorktreeId; commit: string | null; count: number; fileLevelCount: number }
  >();
  let count = 0;
  for (const s of states.groups) {
    if (s.validity !== "current" || s.origin?.kind !== "inherited") continue;
    count += s.count;
    const id = JSON.stringify([s.origin.worktreeId, s.origin.commit]);
    const group = groups.get(id) ?? {
      worktreeId: s.origin.worktreeId,
      commit: s.origin.commit,
      count: 0,
      fileLevelCount: 0,
    };
    group.count += s.count;
    if (s.kind === "file") group.fileLevelCount += s.count;
    groups.set(id, group);
  }
  const sources: InheritedSource[] = [...groups.values()]
    .map((g) => ({ ...g, worktreeRoot: store.worktrees.get(g.worktreeId)?.root ?? null }))
    .sort(
      (a, b) =>
        b.count - a.count ||
        a.worktreeId.localeCompare(b.worktreeId) ||
        String(a.commit).localeCompare(String(b.commit)),
    )
    .map(({ worktreeId, worktreeRoot, commit, count, fileLevelCount }) => ({
      worktreeId,
      worktreeRoot,
      commit,
      count,
      fileLevelCount,
    }));
  return { count, sources };
}

/** The `testFileId`s the open runs hold. */
export function openFiles(runs: readonly RunRecord[]): ReadonlySet<string> {
  return new Set(runs.flatMap((run) => run.testFiles.map(testFileId)));
}

/**
 * Known states are authoritative for check counts and pending phase. A
 * pending check without a phase takes its test file's phase from
 * `test_file_keys`, else counts as queued. A pending check of a file an open
 * run holds counts as running, though a re-key queued it under its new key
 * (011 C15, gh-17 finding 3), and so does such a file without checks.
 */
export function breakdown(
  states: WorktreeStates,
  keys: readonly TestFileKeyRecord[],
  running: ReadonlySet<string>,
  onRequest: ReadonlySet<string>,
): CheckBreakdown {
  const filePhase = new Map(keys.map((k) => [testFileId(k.testFile), k.pending]));
  const currentByOutcome = { pass: 0, fail: 0, skip: 0, unknown: 0 };
  const pendingByPhase = { queued: 0, running: 0, onRequest: 0 };
  const fileLevelByOutcome = { pass: 0, fail: 0, skip: 0, unknown: 0 };
  const fileLevelByPhase = { queued: 0, running: 0, onRequest: 0 };
  for (const g of states.groups) {
    if (g.kind === "setup" || g.validity !== "current") continue;
    currentByOutcome[g.outcome] += g.count;
    if (g.kind === "file") fileLevelByOutcome[g.outcome] += g.count;
  }
  for (const [id, file] of states.files) {
    const held = running.has(id);
    // Row 011-426: the queued checks of a file that waits for a request are on request.
    const queued = onRequest.has(id) ? "onRequest" : "queued";
    for (const kind of ["test", "file"] as const) {
      const phases = phasesOf(file.pending[kind], held, filePhase.get(id));
      pendingByPhase[queued] += phases.queued;
      pendingByPhase.running += phases.running;
      if (kind !== "file") continue;
      fileLevelByPhase[queued] += phases.queued;
      fileLevelByPhase.running += phases.running;
    }
  }
  const withChecks = (id: string) => (states.files.get(id)?.checks.count ?? 0) > 0;
  const without = keys.filter((k) => !withChecks(testFileId(k.testFile)));
  return {
    currentByOutcome,
    pendingByPhase: phasesWithoutZero(pendingByPhase),
    fileLevelByOutcome,
    fileLevelByPhase: phasesWithoutZero(fileLevelByPhase),
    testFiles: keys.length,
    testFilesWithoutChecks: without.length,
    testFilesWithoutChecksRunning: without.filter(
      (k) => k.pending === "running" || (k.pending !== null && running.has(testFileId(k.testFile))),
    ).length,
  };
}

/** Row 011-426: `onRequest` only when not zero, as payloads before it read. */
function phasesWithoutZero({ onRequest, ...phases }: Required<PendingByPhase>): PendingByPhase {
  return onRequest === 0 ? phases : { ...phases, onRequest };
}

/**
 * What found the fault, by the recovery note's `found` (row 011-391); `{at}`
 * is when it was marked. `unknown` (a mark cut short, row 011-392 d) has no
 * entry: its note names no finder.
 */
const FINDERS: Readonly<Record<string, string>> = {
  start: "a daemon start's open of the store",
  "full-check": "the full integrity check{at}",
  daemon: "a daemon's read or write of the store{at}",
  hook: "a hook's open, read or write of the store{at}",
};

/** Spec 001 D12: "status says the baseline was lost." */
export function recoveryNote(raw: string | null): string | null {
  if (raw === null) return null;
  try {
    const { at, movedTo, check, checkedAt, found, markedAt } = JSON.parse(raw) as Record<
      string,
      unknown
    >;
    const when = typeof at === "number" ? ` at ${new Date(at).toISOString()}` : "";
    // Row 011-226: the mark of a failed full check; row 011-391: or what else found the fault.
    const finder = found ?? (check === "full" ? "full-check" : undefined);
    const by = typeof finder === "string" ? FINDERS[finder] : undefined;
    const markAt = finder === "full-check" ? checkedAt : markedAt;
    const marked =
      typeof markAt === "number" && markAt > 0 ? ` at ${new Date(markAt).toISOString()}` : "";
    const foundBy = by === undefined ? "" : `: ${by.replace("{at}", marked)} found a fault`;
    const where = typeof movedTo === "string" ? ` (corrupt file moved to ${movedTo})` : "";
    return `store was recovered from corruption${when}${foundBy}; the baseline was lost${where}`;
  } catch {
    return `store was recovered from corruption; the baseline was lost (${raw})`;
  }
}
