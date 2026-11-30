import type { CommitAskRequest, CommitSnapshot, CommitWakeRequest } from "../types/commit-ask.js";
import type { EpochMs, RelativePath, WorktreeId } from "../types/common.js";
import type { DaemonPhase, RemoteSleepOutcome, SyncAnswer, SyncRead } from "../types/daemon.js";
import type {
  ImportOutcome,
  ImportRequest,
  KeepOutcome,
  KeepRequest,
  SentBatch,
} from "../types/daemon-writes.js";
import type { TestFileRef } from "../types/keys.js";
import type {
  FullSuiteCheckpoint,
  FullSuiteRequest,
  NarrowRunOptions,
} from "../types/scheduler.js";
import type { GroupRequested, HeldBy } from "./run-group.js";
import type { SlowSuiteRequested } from "./run-slow.js";

/** What the front desk worker needs to answer on its own. */
export interface DeskIdentity {
  readonly socketPath: string;
  readonly worktreeId: WorktreeId;
  readonly root: string;
  readonly squealVersion: string;
  readonly startedAt: EpochMs;
  /** `DaemonRecord.token` (task 001-270). */
  readonly token: string;
  /** Spec 021 D15: the store's `user_version`, which a sent write must match; absent: no writes taken. */
  readonly storeSchema?: number;
  /** Spec 023 D7.3 as amended (row 023-40c): a commit daemon, which answers `status --at --run` asks. */
  readonly commit?: true;
}

/** Main thread to front desk. */
export type ToDesk =
  | { readonly type: "bind"; readonly identity: DeskIdentity }
  | { readonly type: "phase"; readonly phase: DaemonPhase }
  /** Row 023-40c: a commit daemon's setup and asks, at each change. */
  | { readonly type: "commit-state"; readonly snapshot: CommitSnapshot }
  | {
      readonly type: "run-all-result";
      readonly id: string;
      readonly checkpoint: FullSuiteCheckpoint | null;
      readonly error: string | null;
    }
  | {
      readonly type: "run-slow-result";
      readonly id: string;
      readonly requested: SlowSuiteRequested | null;
      readonly error: string | null;
    }
  | {
      /** Spec 019 D6: `requested` `null` with no `error` is a group the policy does not have. */
      readonly type: "run-group-result";
      readonly id: string;
      readonly requested: GroupRequested | null;
      readonly error: string | null;
    }
  | {
      /** Row 011-302: what holds pending `run-group` request `id`, each time it changes. */
      readonly type: "run-group-held";
      readonly id: string;
      readonly holder: HeldBy;
    }
  | {
      /** Row 011-302: a step that may block the main thread started (`since`) or ended (`null`). */
      readonly type: "main-step";
      readonly operation: string;
      readonly since: EpochMs | null;
    }
  | {
      readonly type: "sync-result";
      readonly id: string;
      readonly answer: SyncAnswer | null;
      readonly error: string | null;
    }
  | {
      readonly type: "hold-result";
      readonly id: string;
      readonly holding: boolean | null;
      readonly error: string | null;
    }
  | {
      /** Review 0.1.616 B7: how `remote-sleep` request `id` went. */
      readonly type: "remote-sleep-result";
      readonly id: string;
      readonly outcome: RemoteSleepOutcome | null;
      readonly error: string | null;
    }
  | {
      /** Spec 021 D15: how sent write `id` went; `error` `null` once written. */
      readonly type: "write-result";
      readonly id: string;
      readonly error: string | null;
    }
  | {
      /** Spec 021 D15 (row 021-20): how import `id` ended. */
      readonly type: "import-result";
      readonly id: string;
      readonly outcome: ImportOutcome;
    }
  | {
      /** Row 021-20, part two: how keep try `id` ended. */
      readonly type: "keep-result";
      readonly id: string;
      readonly outcome: KeepOutcome;
    }
  | { readonly type: "close" };

/** Front desk to main thread. */
export type FromDesk =
  | { readonly type: "listening" }
  | { readonly type: "failed"; readonly error: string }
  | { readonly type: "activity" }
  | { readonly type: "nudge" }
  | { readonly type: "retry" }
  | { readonly type: "run-all"; readonly id: string; readonly request: FullSuiteRequest }
  | { readonly type: "run-slow"; readonly id: string }
  | {
      readonly type: "run-group";
      readonly id: string;
      readonly group: string;
      /** Row 019-49: a narrow run's paths; absent, the whole group. */
      readonly paths?: readonly RelativePath[];
      /** Row 023-34: a `status --at --run` narrow run's identity and lead. */
      readonly options?: NarrowRunOptions;
    }
  | {
      readonly type: "sync";
      readonly id: string;
      readonly paths?: readonly RelativePath[];
      /** Spec 026 D14.5: absent, a wait. */
      readonly read?: SyncRead;
    }
  | { readonly type: "hold"; readonly id: string }
  | { readonly type: "remote-sleep"; readonly id: string }
  /** Row 023-40c: a `status --at --run` call's ask of a commit daemon; row 023-94: or a wake. */
  | { readonly type: "commit-ask"; readonly request: CommitAskRequest | CommitWakeRequest }
  | { readonly type: "resume" }
  | {
      readonly type: "write";
      readonly id: string;
      readonly batch: SentBatch;
      /** Spec 025 D9: when the front desk posted it, for the main thread's queue wait. */
      readonly queuedAt: EpochMs;
    }
  | { readonly type: "import"; readonly id: string; readonly request: ImportRequest }
  | { readonly type: "keep"; readonly id: string; readonly request: KeepRequest }
  | {
      readonly type: "promote";
      readonly testFiles: readonly TestFileRef[];
      readonly withinMs: number;
      /** Row 024-01: `PromoteRequest.wakeCatchUp`. */
      readonly wakeCatchUp?: true;
      /** Row 011-445: `PromoteRequest.selected`. */
      readonly selected?: number;
    }
  | {
      readonly type: "focus";
      readonly testFiles: readonly TestFileRef[];
      readonly texts: readonly string[];
      readonly withinMs: number;
    }
  | { readonly type: "stop" }
  | { readonly type: "step-down"; readonly version: string }
  | { readonly type: "closed" };
