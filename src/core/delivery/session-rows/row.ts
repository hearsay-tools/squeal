import type { WorktreeId } from "../../types/common.js";
import type { SessionRowName, Store } from "../../types/store.js";
import type { AtEnd } from "./at-end.js";
import type { AtRegistration } from "./at-registration.js";
import type { AtTell } from "./at-tell.js";

/*
 * Per-session `meta` row declaration types (row 005-134).
 * Each row states its key, parsing, serialization and clear rule once in its
 * own file. `registration`, `tell` and `end` stay optional until rows 005-135
 * through 005-137 each make one required and populate it.
 */

/** Remove this session's slot, following the row's `clear` rule. */
export const CLEAR: unique symbol = Symbol("session-row:clear");

/** Write nothing to this session's slot. */
export const KEEP: unique symbol = Symbol("session-row:keep");

/** Next action for a session's slot: a value to write, `CLEAR`, or `KEEP`. */
export type Next<V> = V | typeof CLEAR | typeof KEEP;

/** One step for a row at moment `At`; `current` reads the slot only when called. */
export type Step<At, V> = (at: At, current: () => V) => Next<V>;

export interface SessionRow<V, C = unknown, N extends SessionRowName = SessionRowName> {
  readonly name: N;
  readonly key: (worktreeId: WorktreeId) => string;
  readonly parse: (stored: unknown) => V;
  readonly stored: (value: V) => unknown;
  readonly merge?: (next: unknown, previous: unknown) => unknown;
  readonly clear: "write" | "if-present";
  readonly registration: AtRegistration<V>;
  readonly tell?: AtTell<V, C>;
  readonly end: AtEnd<V>;
  readonly registration?: AtRegistration<V>;
  readonly tell: AtTell<V, C>;
  readonly end?: AtEnd<V>;
}

/** A per-session row with its own JSON shape and writer (`registeredLeft`, `registeredKeys`). */
export interface OwnRow<N extends SessionRowName = SessionRowName> {
  readonly name: N;
  readonly key: (worktreeId: WorktreeId) => string;
  readonly holds: (store: Store, worktreeId: WorktreeId, slotName: string) => boolean;
  readonly forget?: (store: Store, worktreeId: WorktreeId, slotName: string) => void;
  readonly registration: { readonly at: "take-up" };
  readonly tell?: { readonly as: "outside"; readonly writer: string };
  readonly end: AtEnd<never>;
  readonly registration?: { readonly at: "take-up" };
  readonly tell: { readonly as: "outside"; readonly writer: string };
  readonly end?: AtEnd<never>;
}

/** Checks a slot row declaration where it is written while preserving its literal `name`. */
export function defineRow<V, C = unknown, const N extends SessionRowName = SessionRowName>(
  row: SessionRow<V, C, N>,
): SessionRow<V, C, N> {
  return row;
}

/**
 * Any row in `SESSION_ROWS`.
 */
// biome-ignore lint/suspicious/noExplicitAny: the list holds rows of different value and change types, and a walk hands a row's value only to that row's own functions
export type ListedRow = SessionRow<any, any, SessionRowName> | OwnRow<SessionRowName>;

/** Checks an own-writer row declaration where it is written while preserving its literal `name`. */
export function defineOwnRow<const N extends SessionRowName>(row: OwnRow<N>): OwnRow<N> {
  return row;
}
