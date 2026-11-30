import type { CommitSnapshot } from "../types/commit-ask.js";
import type { EpochMs, WorktreeId } from "../types/common.js";
import type { DaemonPhase } from "../types/daemon.js";
import type { RpcCall, RpcReply } from "./requests-rpc.js";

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
      /** Row 011-302: a step that may block the main thread started (`since`) or ended (`null`). */
      readonly type: "main-step";
      readonly operation: string;
      readonly since: EpochMs | null;
    }
  | RpcReply
  | { readonly type: "close" };

/** Front desk to main thread. */
export type FromDesk =
  | { readonly type: "listening" }
  | { readonly type: "failed"; readonly error: string }
  | RpcCall
  | { readonly type: "closed" };
