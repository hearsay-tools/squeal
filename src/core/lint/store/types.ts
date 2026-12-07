import type { PruneSlice } from "../../store/prune.js";
import type { AbsolutePath, EpochMs, RelativePath, WorktreeId } from "../../types/common.js";
import type { Consumer } from "../../types/delivery.js";
import type { CheckKey } from "../../types/keys.js";
import type {
  LintCheckId,
  LintKnownState,
  LintOutcome,
  LintResult,
  LintTool,
  LintTransition,
  LintViewEntry,
} from "../../types/lint.js";

/** Spec 017 D5, D6: results by check and key, shared by every worktree. */
export interface LintResultRepo {
  get(check: LintCheckId, key: CheckKey): LintResult | null;
  /** Stores a result. One already stored at its check and key is replaced: a later run is the truer one. */
  put(result: LintResult, at: EpochMs): void;
  /** A worktree took the result by lookup (D7): it is kept as recently used. */
  use(check: LintCheckId, key: CheckKey, at: EpochMs): void;
}

/** Which states `LintStateRepo.list` returns; every field narrows. */
export interface LintStateFilter {
  readonly paths?: readonly RelativePath[];
  readonly outcome?: LintOutcome;
  /** One tool's checks (D11): a pass reads its own; absent, every tool's. */
  readonly tool?: LintTool;
}

/** Spec 017 D6: each worktree's lint states, one per file and tool. */
export interface LintStateRepo {
  list(worktreeId: WorktreeId, filter?: LintStateFilter): readonly LintKnownState[];
  upsertMany(states: readonly LintKnownState[]): void;
  removeMany(worktreeId: WorktreeId, checks: readonly LintCheckId[]): void;
}

/**
 * A transition with its row id. Writers take the store's lock in turn and
 * no row is deleted, so ids grow in the order the writes commit: a reader
 * that saw id `n` saw every transition before it. A consumer's told mark
 * (D8) is an id, not a clock. A later prune must keep the newest row.
 */
export interface LintTransitionRecord extends LintTransition {
  readonly id: number;
}

/** Spec 017 D2: each worktree's lint transitions, oldest first. */
export interface LintTransitionRepo {
  append(transitions: readonly LintTransition[]): void;
  history(worktreeId: WorktreeId, check: LintCheckId): readonly LintTransition[];
  /** The worktree's transitions after row `id`, oldest first. */
  after(worktreeId: WorktreeId, id: number): readonly LintTransitionRecord[];
  /** The last transition of each check in the worktree, oldest first. */
  latest(worktreeId: WorktreeId): readonly LintTransitionRecord[];
  /** The id of the worktree's newest transition; 0 when it has none. */
  lastId(worktreeId: WorktreeId): number;
}

/** Spec 017 D8: what each consumer was told, after 015 D6's views. */
export interface LintViewRepo {
  /** The consumer's entries that are not `pass`. */
  list(consumer: Consumer): readonly LintViewEntry[];
  writeMany(consumer: Consumer, entries: readonly LintViewEntry[]): void;
  removeMany(consumer: Consumer, checks: readonly LintCheckId[]): void;
  clear(consumer: Consumer): void;
}

/** Facts of the lint pass that are no check's, by key. */
export interface LintMetaRepo {
  get(key: string): string | null;
  set(key: string, value: string): void;
  delete(key: string): void;
}

/** Spec 017 D6: the lint store, `<common-dir>/squeal/lint.sqlite`. */
export interface LintStore {
  readonly path: AbsolutePath;
  /** `PRAGMA user_version` of the open database. */
  readonly schemaVersion: number;
  readonly meta: LintMetaRepo;
  readonly results: LintResultRepo;
  readonly states: LintStateRepo;
  readonly transitions: LintTransitionRepo;
  readonly views: LintViewRepo;
  /** One `BEGIN IMMEDIATE` write transaction; nested calls are savepoints. */
  transaction<T>(fn: () => T): T;
  /** One read transaction: every statement in `fn` sees one committed state, and nothing is written. */
  read<T>(fn: () => T): T;
  /** Row 017-42: 011 C7 for the lint store, every slice at once. */
  prune(options: LintPruneOptions): LintPruneReport;
  /** Row 017-42: `prune` as slices, one transaction each; `counts` fills in as they run. */
  pruneSlices(options: LintPruneOptions, counts: LintPruneCounts): Iterable<PruneSlice>;
  close(): void;
}

/** A worktree the main store still names, as the lint prune keeps it (row 017-42). */
export interface LintPruneWorktree {
  readonly id: WorktreeId;
  /** Its root: oxlint's cache entry is kept by root (`oxlint.cache:<root>`). */
  readonly root: AbsolutePath;
}

/** What the lint prune keeps (row 017-42, after `CodePruneOptions`). */
export interface LintPruneOptions {
  readonly now: EpochMs;
  readonly retentionDays: number;
  /** The live worktrees when the prune starts; the others' rows go. */
  readonly worktrees: readonly LintPruneWorktree[];
  readonly consumers: readonly Consumer[];
  /**
   * The live worktrees now, asked again under the write lock before each
   * delete of a worktree's rows, so a worktree registered after the prune
   * read `worktrees` keeps what it wrote meanwhile. Absent: `worktrees`.
   */
  readonly relist?: () => readonly LintPruneWorktree[];
  /**
   * The registered consumers now, asked before the view key search and again
   * under the write lock before each delete of unregistered consumers' views,
   * so a consumer registered mid-prune keeps its live lint view (review
   * 0.1.773 B1). Absent: `consumers`.
   */
  readonly relistConsumers?: () => readonly Consumer[];
}

/** What a lint prune removed so far, filled in as its slices run (row 017-42). */
export type LintPruneCounts = { -readonly [K in keyof LintPruneReport]: LintPruneReport[K] };

export interface LintPruneReport {
  readonly worktreesRemoved: number;
  readonly viewsRemoved: number;
  readonly resultsRemoved: number;
  readonly checksRemoved: number;
}

/**
 * Why the lint store was not opened. `off`: `lint.enabled` is false, so
 * nothing on disk is touched (goal 1). `missing`: a reader asked not to
 * create it. `newer-schema` and `corrupt` as for the main store (011 C7).
 */
export type LintStoreOpenFailure =
  | { readonly reason: "off" }
  | { readonly reason: "missing" }
  | { readonly reason: "newer-schema"; readonly found: number; readonly supported: number }
  | { readonly reason: "corrupt"; readonly error: string };
