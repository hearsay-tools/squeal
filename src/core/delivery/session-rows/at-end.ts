import type { WorktreeId } from "../../types/common.js";
import type { SessionRowName, Store } from "../../types/store.js";
import type { Resumed } from "./at-registration.js";

/*
 * End-of-session moment and `AtEnd` declaration type (row 005-134).
 * Plain moment interface for now; row 005-135 adds its fields, brand and builders.
 */

/** Moment built after parking and unregistering, or on 12-hour expiry. */
export interface Departure {
  readonly moment: "departure";
}

export type AtEnd<V> =
  | {
      readonly clears: true;
      readonly parks?: (value: V) => Partial<Resumed>;
      readonly then?: (store: Store, worktreeId: WorktreeId) => void;
    }
  | { readonly with: SessionRowName }
  | { readonly park: "itself" | "moved-into" | "kept-beside"; readonly why: string };
