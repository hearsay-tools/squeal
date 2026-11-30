import type { NotDeterminedReason } from "../commit/at-keys-checkout.js";
import type { Changed } from "../commit/at-keys-walk.js";
import type { AbsolutePath, RelativePath } from "../types/common.js";
import type { CheckKey } from "../types/keys.js";
import type { ResultRecord } from "../types/store-records.js";

/*
 * Spec 023 (card 3, row 023-96): the facts gathered for a commit side and
 * each of its test files, and the closed reason-data types shared by `decide`
 * and both commands' words files.
 */

export type { NotDeterminedReason };

/** Next check of a refused remote disk (mirrors `NextCheck` in `src/cli/remote-outage-text.ts`). */
export interface CommitSideNextCheck {
  readonly at: string;
  readonly force: boolean;
}

/** A remote's recorded outage under `whenLost: "not-run"` (mirrors `RemoteOutage`). */
export interface CommitSideOutage {
  readonly remote: string;
  readonly state: "unreachable" | "refused" | "not connected";
  readonly reason: string | null;
  readonly since: string | null;
  readonly nextCheck?: CommitSideNextCheck | null;
}

/** Why the commit daemon was not reached or its read failed. */
export type Unreached =
  | { readonly kind: "none" }
  | { readonly kind: "problem"; readonly text: string; readonly late?: boolean }
  | { readonly kind: "read failed"; readonly detail: string }
  | { readonly kind: "tree read failed"; readonly detail: string }
  | { readonly kind: "budget" };

/** Why a commit daemon whose listing never completed lists no test file (as data). */
export type UnlistedWhy =
  | { readonly kind: "open failed"; readonly detail: string }
  | { readonly kind: "dormant"; readonly pools: string | null }
  | {
      readonly kind: "outage";
      readonly outage: CommitSideOutage;
      readonly root?: AbsolutePath;
    };

/** Why the commit daemon kept no result after a run or wait. */
export type KeptWhy =
  | { readonly kind: "summary"; readonly summary: string }
  | { readonly kind: "no result"; readonly key: CheckKey };

/** The commit daemon's setup state, as gathered for a daemon side. */
export type SideSetup =
  | { readonly phase: "ready" }
  | { readonly phase: "installing" }
  | { readonly phase: "failed"; readonly text: string }
  | { readonly phase: "changed"; readonly changed: Changed }
  | { readonly phase: "unreached"; readonly why: Unreached };

/** A checkout failure gathered from `keysAtCommit` (`at.failure`). */
export interface CheckoutFailure {
  readonly reason: string;
  readonly detail: string;
}

/** What happens to a keyed file when the checkout tree changed (decision 3, rule 1). */
export type ChangedPolicy = "not comparable" | "not comparable (condition)" | "run unstored";

/** Which stored results may be read without re-running (decision 3). */
export type StoredPolicy = "any" | "reusable" | "none";

/** Which files a non-`changed` daemon setup (`unreached`, `failed`, `installing`) covers. */
export type SetupCovers = "files with no row" | "every file";

/** Facts that hold for the whole commit side. */
export interface SideFacts {
  readonly source: "checkout" | "daemon";
  readonly commit: string;
  /** Daemon side: the daemon's setup state (`asked.setup` / `readyTree`). */
  readonly setup?: SideSetup;
  /**
   * Daemon side: which files `unreached`, `failed` and `installing` cover:
   * `"files with no row"` (`status --at`, `status-at-commit-rows.ts:131,172-192`), or
   * `"every file"` (`proof`, `proof-green.ts:131-133,248-269`). `changed` always covers
   * every file. Defaults to `"files with no row"`.
   */
  readonly setupCovers?: SetupCovers;
  /** Checkout side: the first path changed by git, install, or run (`at.changed` / `change`). */
  readonly changed?: Changed;
  /** Checkout side: why the checkout failed (`at.failure`). */
  readonly checkoutFailed?: CheckoutFailure;
  /** Daemon side: why a daemon whose listing never completed lists nothing (`unlistedWhy` as data). */
  readonly unlisted?: UnlistedWhy;
  /** Daemon side: whether the call knows the change's selection (`chose` in `status-at-commit-rows.ts:94`). */
  readonly selection?: boolean;
  /** Decision 3: policy for a keyed file in a changed checkout; defaults to `"not comparable"`. */
  readonly onChanged?: ChangedPolicy;
  /** Decision 3: which stored results are readable; defaults to `"any"`. */
  readonly stored?: StoredPolicy;
}

/** How one test file is listed on the commit side. */
export type FileListing =
  | { readonly kind: "keyed"; readonly key: CheckKey }
  | { readonly kind: "unkeyed"; readonly at: "open" | "read" }
  | { readonly kind: "keyer"; readonly reason: NotDeterminedReason; readonly detail: string }
  | { readonly kind: "unlisted"; readonly wasListed?: boolean };

/** One stored result record at the file's key, marked when the side's own tree wrote it. */
export interface SideRecord {
  readonly record: ResultRecord;
  /** True when `record.provenance.worktreeId === treeId` (the commit daemon's worktree). */
  readonly byTree: boolean;
}

/** Why an ask for this file failed, was refused, or was not kept (`proof-green-run.ts:62-68`). */
export interface FileAskError {
  readonly why: "refused" | "failed" | "not kept";
  readonly text: string | null;
}

/** The file's project setup failed in the daemon (`status-at-after.ts:59-61`). */
export interface ProjectSetupFailure {
  readonly group: string;
  readonly text: string;
}

/**
 * The daemon stored results at a newer key than the one captured early
 * (`status-at-after.ts:48-58`, review 0.1.685 B1).
 */
export interface OtherKeyStored {
  readonly stored: CheckKey;
  readonly asked: CheckKey;
}

/** Facts gathered for one test file on a commit side. */
export interface FileFacts {
  /** Whether the commit's tree holds the file (`tree.has(ref.path)` / `committed.has(ref.path)`). */
  readonly inCommit?: boolean;
  /** How the file is listed on the side. Defaults to `{ kind: "unlisted" }` when omitted. */
  readonly listing?: FileListing;
  /** Daemon side (`proof-green-rows.ts:43`): the file's closure is not stored for its key. */
  readonly closureNotStored?: boolean;
  /** Checkout side (`proof-side.ts:152-155`): source path imported by the test that the code version lacks. */
  readonly missingImport?: { readonly path: RelativePath; readonly code: string };
  /** Call's own D4.9 check (`proof-side.ts:156`, `proof-green.ts:147`): path git does not hold at the commit. */
  readonly needs?: RelativePath;
  /** Daemon's D4.9 refusal (`status-at-commit-rows.ts:128-129`, `proof-green-run.ts:143`). */
  readonly daemonRefused?: string;
  /** Folder reader (`status-at-commit-rows.ts:103-112`, `proof-green-run.ts:99,147-150`): daemon's text when only another tree's result exists. */
  readonly ownOnly?: string;
  /** Records stored at the file's key, each marked when the side's own tree wrote it. */
  readonly records?: readonly SideRecord[];
  /** Checkout side (`proof-side.ts:233`): stored failure lacks stage (cannot prove a side). */
  readonly lacksStage?: boolean;
  /**
   * Proof green daemon (`proof-green-run.ts:57,81-83`): terminal for this file —
   * budget expired before `askGreen` ran; overrides refusal, listing, key and records.
   */
  readonly terminalBudget?: boolean;
  /**
   * Proof green daemon (`proof-green-run.ts:62-68,81-83`): terminal for this file —
   * `askGreen` was refused, failed or not kept; overrides refusal, listing, key and records.
   */
  readonly terminalAsk?: FileAskError;
  /**
   * Daemon side: later explanatory pending phase for a queued file (`status-at-after.ts:44-47`:
   * queue pending or later row's pending) and proof's post-wait pending (`proof-green-run.ts:162`).
   */
  readonly pending?: "queued" | "running";
  /**
   * Daemon side (`status-at-after.ts:48-58`, review 0.1.685 B1): for a queued file,
   * the later row's key differs from the early captured key and has stored results.
   */
  readonly otherKey?: OtherKeyStored;
  /** Daemon side (`status-at-after.ts:59-61`): the file's project setup failed. */
  readonly projectSetup?: ProjectSetupFailure;
  /** Daemon side (`status-at-after.ts:65-66`, `proof-green-run.ts:164`): why the daemon kept no result after a run or wait. */
  readonly kept?: KeptWhy;
  /**
   * Daemon side (`status-at-commit-rows.ts:142-143`, review 0.1.685 B1): the early row's
   * own pending mark, read only after the queued-file reasons (`pending`, `otherKey`,
   * `projectSetup`, `kept`) answer nothing.
   */
  readonly rowPending?: "queued" | "running";
  /** Daemon side (`status-at-commit-rows.ts:88,144`, `proof-green-run.ts:96,153`): this call's ask queued the file. */
  readonly queued?: boolean;
  /** Daemon side (`status-at-commit-rows.ts:114-118,145`): static closure completeness when not selected. */
  readonly closure?: "complete" | "incomplete" | "unchecked";
}
