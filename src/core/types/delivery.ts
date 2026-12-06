import type { CheckId } from "./check.js";
import type { CodeNews, CodeRegistration } from "./code-delivery.js";
import type {
  AbsolutePath,
  CommitSha,
  EpochMs,
  PayloadSchemaVersion,
  RelativePath,
  RevisionNumber,
  SourceLocation,
  TestFileFrame,
  WorktreeId,
} from "./common.js";
import type { CheckKey } from "./keys.js";
import type { LintNews, LintRegistration } from "./lint-delivery.js";
import type { HoldChange } from "./standing.js";
import type {
  DiagnosticFingerprint,
  FlakyNote,
  KnownOutcome,
  ResultOrigin,
  TransitionKind,
  Validity,
} from "./state.js";
import type {
  DaemonLiveness,
  IgnoredConfigRule,
  KnownFailure,
  RetryFact,
  StatusHeader,
  StatusResult,
} from "./status.js";

/** Agent id of a session's main agent. */
export const MAIN_AGENT = "main";

/**
 * One receiver of deltas.
 *
 * Spec 001 D6: "A consumer is `(worktree, session id, agent id or
 * \"main\")`."
 */
export interface Consumer {
  readonly worktreeId: WorktreeId;
  readonly sessionId: string;
  /** Harness agent id, or `MAIN_AGENT`. */
  readonly agentId: string;
}

/**
 * What a consumer was last told about one check.
 *
 * Spec 001 D6: "Its view is the state and fingerprint last told to it for each
 * check."
 */
export interface ViewEntry {
  readonly check: CheckId;
  readonly outcome: KnownOutcome;
  readonly fingerprint: DiagnosticFingerprint | null;
  readonly toldAt: EpochMs;
}

/** `HarnessDelivery.endTurn`: the revision the caller decided at. */
export interface EndTurnOptions {
  readonly atRevision?: RevisionNumber;
  /**
   * Task 001-295 (review wave 13am, B1): a main agent's Stop that leaves its
   * slow files to the waiting Stop entry records that (`StopHandoff`) in the
   * idle state it writes.
   */
  readonly handoff?: boolean;
  /**
   * Row 011-474: `"pending"` waits only for test files pending now, leaving out
   * entries already undelivered (OpenCode's idle after a continued turn, lessons
   * defect 5). Default: both pending files and undelivered entries.
   */
  readonly waitFor?: "pending";
}

/**
 * Task 001-295 (review wave 13am, B1): a Stop's silent end that leaves the
 * slow files to the waiting Stop entry beside it, and when. Task 001-305:
 * the waiting entry decides from what the consumer was told, so it needs no
 * list of what was owed.
 */
export interface StopHandoff {
  readonly at: EpochMs;
}

/**
 * One notable difference between a consumer's view and the known state of a
 * check that still has one.
 *
 * Spec 001 D6: "keeps only notable differences (the transition kinds above,
 * evaluated between what was told and what is known now)".
 */
export interface TransitionEntry {
  readonly check: CheckId;
  readonly kind: TransitionKind;
  readonly from: KnownOutcome | null;
  readonly to: KnownOutcome;
  /** Validity of the `to` state; a `fail` may be `pending` again at the current revision. */
  readonly validity: Validity;
  readonly observedAt: RevisionNumber;
  readonly origin: ResultOrigin;
  /**
   * Root of the worktree an inherited result came from, from the `worktrees`
   * table. Absent for own results and when that worktree has no row.
   */
  readonly originRoot?: AbsolutePath;
  /**
   * Spec 018 D4: the source label of the import an imported result came
   * from (`CI run <id> on <repository> at <commit8>`). Absent for other
   * origins and when the store holds no row of the import.
   */
  readonly originSource?: string;
  readonly summary: string | null;
  readonly location: SourceLocation | null;
  /**
   * For a failure whose `location` is not in its check's own test file: the
   * first frame in that file, read from the stored row behind it (011 C5 as
   * amended 2026-10-21, gh-67). Absent when there is none or no such row.
   */
  readonly testFileFrame?: TestFileFrame;
  /**
   * True for a `first-seen-fail` first observed by the worktree's baseline
   * checkpoint. Spec 001 D6: "Failures first observed by the baseline run
   * after registration are delivered once, in a batch labelled as baseline
   * findings." Absent means false.
   */
  readonly baseline?: boolean;
  /**
   * The check's flaky note when it was recorded under the worktree's current
   * key for the check's test file: the same inputs both failed and passed
   * (spec 001 D6 as amended, task 001-170). Absent otherwise.
   */
  readonly flaky?: FlakyNote;
  /**
   * With `flaky` on a `fail-to-pass`: the agent's retry whose run passed at
   * the key (spec 001 D6, 001-368), so the pass names the reason it gave.
   */
  readonly retry?: RetryFact;
  /**
   * For a failure: the paths of its test file's closure (`TestFileRecord`)
   * changed in this worktree since the consumer registered, the revisions
   * after its registration revision. Empty when none is; absent when it is
   * not known (no closure stored, or a consumer registered before the
   * registration revision was recorded). Inherited results are read against
   * this worktree's changes too. Task 001-91, lessons defect 16.
   */
  readonly changesInClosure?: readonly RelativePath[];
  /**
   * For a failure that is a test or hook timeout: the one-minute load
   * average when it ran (`CheckError.loadAverage`). Task 001-91.
   */
  readonly loadAverage?: number;
  /**
   * For a `first-seen-fail` with no earlier state told: its baseline, the
   * stored result at the key its test file had when the consumer registered,
   * from any worktree (011 C5 as amended, gh-32). Absent when the consumer's
   * registration is not known.
   */
  readonly beforeEdits?: BeforeEdits;
}

/**
 * 011 C5 as amended (gh-32, task 011-18): what the shared store holds for a
 * check at the key it had when the session registered, looked up and never
 * run for this purpose. `none` names the registration revision's commit, the
 * checkout that would settle it (`null` when none was recorded); `fail` names
 * the worktree and commit of the run that stored the failure.
 */
export type BeforeEdits =
  | { readonly outcome: "none"; readonly commit: CommitSha }
  | {
      readonly outcome: "fail";
      readonly worktreeId: WorktreeId;
      readonly worktreeRoot: AbsolutePath | null;
      readonly commit: CommitSha;
    }
  | { readonly outcome: "pass" };

/**
 * A check told to this consumer as failing that has no known state any more:
 * the runner stopped reporting it (renamed or deleted test, a file-level
 * failure gone after a fix). Not a transition: nothing is recorded in the
 * audit log.
 *
 * Spec 001 D6: "A check retired while the last state told to a consumer was
 * `fail` is delivered once to that consumer as resolved, worded as no longer
 * reported by the runner, so a renamed or deleted failing test never leaves an
 * open failure in an agent's view."
 */
export interface RetiredEntry {
  readonly check: CheckId;
  readonly kind: "fail-retired";
  readonly from: "fail";
  /** No known state: the runner no longer reports the check. */
  readonly to: null;
  /** Fingerprint of the failure that was told. */
  readonly fingerprint: DiagnosticFingerprint | null;
  /** Current revision when the delivery found the check gone. */
  readonly observedAt: RevisionNumber;
}

/** Kind of a delta entry: a transition kind, or `fail-retired`. */
export type DeltaKind = TransitionKind | RetiredEntry["kind"];

/** Discriminated by `kind`. */
export type DeltaEntry = TransitionEntry | RetiredEntry;

/**
 * A delivery: header plus notable differences, failures first.
 *
 * Spec 001 D6: "Failures first observed by the baseline run after
 * registration are delivered once, in a batch labelled as baseline findings."
 * Rendering and the 10,000-character cap are a separate formatter.
 */
export interface Delta {
  readonly schemaVersion: PayloadSchemaVersion;
  readonly consumer: Consumer;
  readonly header: StatusHeader;
  /** `baseline` when every entry is a baseline finding, else `transitions`. */
  readonly label: "transitions" | "baseline";
  /**
   * Empty only when `liveness`, `holds`, an edit line or `code` is set: a
   * delta with nothing to say is `null` at the call site.
   */
  readonly entries: readonly DeltaEntry[];
  /**
   * Set when daemon liveness changed since this consumer was last told; the
   * same value as `header.daemon`. Spec 001 D9 and review wave 3, S2: the
   * header line is delivered once per consumer when liveness changes.
   * Tool-boundary deliveries only; a peek and the idle waiter leave it.
   */
  readonly liveness?: DaemonLiveness;
  /**
   * Row 011-73 (C8 as amended 2026-10-21): set when the holds on the
   * worktree's validation changed since this consumer was last told, at a
   * tool boundary as `liveness` is: one change a hold that started or ended,
   * the ends first (review 0.1.269, B2). Absent from an older Squeal.
   */
  readonly holds?: readonly HoldChange[];
  /**
   * Checks whose known state is `fail` at delivery, any validity, so a
   * report with many recoveries can name what still fails instead of what
   * recovered (task 001-91, lessons defect 15). Absent reads as unknown: the
   * recovered list is shown.
   */
  readonly stillFailing?: readonly CheckId[];
  /**
   * Task 001-224, once per consumer: the first delivery after its first edit
   * says how many test files its edits queued. Tool boundaries and turn
   * starts deliver for it alone; a Stop only beside other news.
   */
  readonly sawEdit?: { readonly queued: number };
  /**
   * Task 001-223: set once every test file the consumer's edits re-keyed is no longer pending.
   * Not set since row 005-93: the own count (`ownEdits`) says it.
   */
  readonly editsSettled?: EditsSettled;
  /**
   * Row 005-93 (c): the test files the consumer's edits affect since its count began, for the
   * news header in place of the worktree's queue. Absent for a consumer with no edit since.
   */
  readonly ownEdits?: OwnEdits;
  /** Row 005-97 (a): the results for the consumer's edits are late; said once per late state. */
  readonly editsLate?: EditsLate;
  /** Row 005-97 (b): Squeal caught up after a late notice; once, never without one before it. */
  readonly caughtUp?: CaughtUp;
  /**
   * Task 001-407: the slow tier's state differs from what this consumer was
   * last shown, so a change delivery carries the slow-tier line.
   */
  readonly slowTierChanged?: true;
  /**
   * Row 019-16 (spec 019 D6): the configured groups whose lane state differs
   * from what this consumer was last shown, by name, so a change delivery
   * carries their lines, as `slowTierChanged` carries the slow-tier line.
   * Row 005-91 (b), review 0.1.527 B1: only theirs, never an unchanged group's.
   */
  readonly groupTiersChanged?: readonly string[];
  /**
   * Row 019-16 (spec 019 D5 step 3): the header's commit report is one this
   * consumer was not shown, so the delivery carries its line once.
   */
  readonly commitChanged?: true;
  /**
   * Row 011-205: this consumer's registration header said the test files
   * were not listed, and this is its first delivery since they are, so its
   * header carries the full counts once. `lookupOnly`: the baseline is
   * `lookup-only`, so it queued none of the test files without checks.
   */
  readonly countsOwed?: { readonly lookupOnly: boolean };
  /**
   * Spec 015 D6: the code changes told with this delivery, after every test
   * entry. Absent while `complexity.enabled` is off, and from an older Squeal.
   */
  readonly code?: CodeNews;
  /**
   * Row 015-27: the known failures at delivery, the `current` ones status
   * counts (011 C6), for the line a delivery whose news is the code's ends
   * with. Set beside `code` or `lint` only.
   */
  readonly knownFailures?: number;
  /**
   * Spec 017 D8: the lint changes told with this delivery, after the code's.
   * Absent while `lint.enabled` is off, and from an older Squeal.
   */
  readonly lint?: LintNews;
}

/** The test files the consumer's edits after revision `since` re-keyed, none pending any more. */
export interface EditsSettled {
  readonly since: RevisionNumber;
  readonly files: number;
  /** Of `files`, those with an unknown check: no result. */
  readonly unknown: number;
}

/**
 * Row 005-93 (c): of the `files` the consumer's edits affect, `owed` have no result yet and
 * `unknown` ran with no result (review 0.1.530 B4); absent reads as 0.
 */
export interface OwnEdits {
  readonly files: number;
  readonly owed: number;
  readonly unknown?: number;
  /**
   * Row 005-162: the revision the count began after, set only when a counted file was last
   * re-keyed before the latest revision, so the header says the count spans earlier edits than
   * the revision it names. Absent: every counted file was re-keyed at the latest revision.
   */
  readonly since?: RevisionNumber;
}

/**
 * Row 005-97 (a), `tasks/005-93/design.md` section 4: why the results for the consumer's edits
 * are late at `revision`. `owed`: `owed` of its `files` have not run, `ageMs` after its edit at
 * `editRevision`; `named` lists them when there are 3 or fewer. `unread`: the change feed has not
 * read edits made after `since`. `unlisted`: `runners` have not listed `revision`'s files.
 */
export type EditsLate =
  | {
      readonly kind: "owed";
      readonly revision: RevisionNumber;
      readonly owed: number;
      readonly files: number;
      readonly editRevision: RevisionNumber;
      readonly ageMs: number;
      readonly named?: readonly string[];
      /**
       * Row 011-399 (gh-233): an owed file whose tier its daemon published as
       * overrunning, so it may be hung; absent with none.
       */
      readonly hung?: string;
    }
  | { readonly kind: "unread"; readonly revision: RevisionNumber; readonly since: EpochMs }
  | {
      readonly kind: "unlisted";
      readonly revision: RevisionNumber;
      readonly runners?: readonly string[];
    };

/** Row 005-97 (b): every one of `files` has run at `revision`; `unknown` of them gave no result. */
export interface CaughtUp {
  readonly revision: RevisionNumber;
  readonly files: number;
  readonly unknown: number;
}

/** Options of `HarnessDelivery.onToolBoundary`. */
export interface ToolBoundaryOptions {
  /**
   * A Stop: news there costs a continuation, so the 001-224 line rides only
   * on a delivery that has other news.
   */
  readonly stop?: boolean;
  /**
   * Task 001-295 (review wave 13am, B2): deliver only while the worktree's
   * latest revision is this one; else write nothing and return `null`, so a
   * caller that decided at a revision never shows a newer header beside it.
   */
  readonly atRevision?: RevisionNumber;
}

/**
 * Result of registering a consumer.
 *
 * Spec 001 D6: "On registration the view is seeded with the current known
 * state of every check, so pre-existing and inherited failures are reported
 * once in the registration header as known failures, not later as
 * transitions."
 */
export interface Registration {
  readonly schemaVersion: PayloadSchemaVersion;
  readonly consumer: Consumer;
  readonly header: StatusHeader;
  readonly knownFailures: readonly KnownFailure[];
  /** Spec 015 D6: the complexity line; absent while `complexity.enabled` is off. */
  readonly code?: CodeRegistration;
  /** Spec 017 D8: the lint line; absent while `lint.enabled` is off. */
  readonly lint?: LintRegistration;
  /** Row 011-275 (gh-120): as `StatusSnapshot.ignoredConfig`; absent when there is none. */
  readonly ignoredConfig?: readonly IgnoredConfigRule[];
}

export interface PeekOptions {
  /** Kinds to return and mark delivered, e.g. `["pass-to-fail"]`. */
  readonly kinds: readonly DeltaKind[];
}

/**
 * Where a consumer is in its agent's turns, task 001-85. `in-turn` from a
 * prompt (or a wake) until a Stop that ends the turn silently; `idle` after
 * it, with what the idle waiter may wake the agent for: the test files
 * (`testFileId`) pending when the turn ended, and with `newTestFiles` checks
 * first observed since, because the runner part of that revision was pending
 * and the test files it adds were not listed yet. A consumer starts idle and
 * waiting for nothing.
 */
export type TurnState =
  | { readonly turn: "in-turn" }
  | {
      readonly turn: "idle";
      readonly testFiles: readonly string[];
      readonly newTestFiles: boolean;
      /**
       * Task 001-89 (review wave 10, S3): the key each of `testFiles` was
       * pending at. A file is waited for only while its key is still that
       * one, so an edit made later, from outside the turn, never wakes the
       * agent. Absent for a file (or a state an older build wrote): waited
       * for until the next turn.
       */
      readonly keys?: Readonly<Record<string, CheckKey | null>>;
      /**
       * Task 001-89: the revision the turn ended at; with `newTestFiles`,
       * only checks observed at or before it are waited for. Absent: any.
       */
      readonly revision?: RevisionNumber;
      /** Task 001-295: set by a Stop that leaves its slow files to the waiting entry. */
      readonly handoff?: StopHandoff;
    };

/** Options of `HarnessDelivery.register`. */
export interface RegisterOptions {
  /**
   * Task 001-89 (review wave 10, S1): the consumer registers in a turn (a
   * prompt or a tool call registered it), in the same transaction, so no
   * result can land between the registration and the turn. Default `false`:
   * it starts idle, waiting for nothing.
   */
  readonly inTurn?: boolean;
  /**
   * Task 001-99 (review wave 10d, S2): the consumer registers at its
   * session's or subagent's start, before any tool call or prompt of its
   * own, so its registration revision holds none of its changes. Only then
   * is the scanned daemon recorded, which "none of the files changed here"
   * needs. Default `false`: a registration after tool calls (PostToolBatch,
   * UserPromptSubmit, Stop) may already hold their edits.
   */
  readonly atStart?: boolean;
  /**
   * Task 001-156: the hook spawned a daemon at this time and its heartbeat
   * has not come. Its header says a daemon is starting, not that none is
   * running, and the consumer hears nothing of the first heartbeat; with no
   * heartbeat within `DAEMON_START_GRACE_MS` a tool boundary says no daemon
   * is validating. Ignored while a daemon heartbeats.
   */
  readonly startingSince?: EpochMs;
  /**
   * Row 005-98: the text this registration owes its consumer until the hook
   * that registered hands it over (`registrationSent`): with the primer or
   * not. Default: none owed, and any owed before is cleared.
   */
  readonly owesText?: { readonly primer: boolean };
}

export interface WaitOptions {
  /** Silent expiry. Spec 001 D9: "Its `timeout` is explicit and long; expiry is silent". */
  readonly timeoutMs: number;
  readonly signal?: AbortSignal;
}

/**
 * The harness-neutral delivery surface the core offers to harness adapters.
 *
 * Spec 001 D9: "The adapter interface implied by Claude Code, Codex, Pi and
 * OpenCode is three operations: `onToolBoundary(consumer) -> delta | none`,
 * `waitForDelta(consumer) -> delta` where the harness can wake an idle agent,
 * and `status()`. Nothing in the core depends on Claude Code."
 *
 * `register` and `unregister` are the consumer lifecycle that SessionStart,
 * SubagentStart and SessionEnd need (D9); they are not push or pull channels.
 */
export interface HarnessDelivery {
  register(consumer: Consumer, options?: RegisterOptions): Promise<Registration>;
  /**
   * Row 005-98: clears the text `consumer`'s registration owes
   * (`RegisterOptions.owesText`) in a write held, like a report (row
   * 011-288), until the hook's output is written. Call last.
   */
  registrationSent(consumer: Consumer): Promise<void>;
  unregister(consumer: Consumer): Promise<void>;

  /**
   * Computes the delta, writes it into the view, returns it. `null` when
   * nothing is notable. Spec 001 D6: "A check that broke and recovered between
   * two deliveries produces nothing."
   */
  onToolBoundary(consumer: Consumer, options?: ToolBoundaryOptions): Promise<Delta | null>;

  /**
   * Like `onToolBoundary`, restricted to entries of `options.kinds`: only
   * those are returned and written into the view, every other difference
   * stays for the next delivery. `null` when none is notable.
   *
   * Spec 001 D9, PreToolUse: "The hook reads regressions through a peek that
   * marks only those entries delivered, so recoveries are not consumed by a
   * denial and the same regression never denies twice."
   */
  peek(consumer: Consumer, options: PeekOptions): Promise<Delta | null>;

  /**
   * Resolves with the first non-empty delta for an idle consumer, or `null`
   * on timeout or abort. Spec 001 D9 as amended (task 001-85): only while the
   * consumer is idle (`TurnState`), and only entries of the test files that
   * were pending when its turn ended; every other difference stays for the
   * next prompt or tool boundary. Delivering wakes the agent, so the consumer
   * is in a turn again.
   */
  waitForDelta(consumer: Consumer, options: WaitOptions): Promise<Delta | null>;

  /**
   * A turn starts (a prompt): the consumer is in a turn, and the delta not yet
   * delivered is returned as `onToolBoundary` would. Task 001-85.
   */
  startTurn(consumer: Consumer): Promise<Delta | null>;

  /**
   * A turn ended silently: the consumer is idle, waiting for the test files
   * pending now and those with a difference not yet delivered. Task 001-85.
   * With `atRevision`, only while the worktree's latest revision is that one:
   * a caller that decided to end the turn at a revision writes nothing when
   * a newer one came meanwhile, and gets `false` (spec 004 D7, task 004-23).
   */
  endTurn(consumer: Consumer, options?: EndTurnOptions): Promise<boolean>;

  status(worktreeId: WorktreeId): Promise<StatusResult>;
}
