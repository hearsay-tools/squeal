import type { Step } from "./row.js";

/*
 * Registration phase moments and `AtRegistration` declaration type (row 005-134).
 * Plain moment interfaces for now; row 005-136 adds their fields, brands and builders.
 */

/** Moment built after `consumers.register`. */
export interface Opened {
  readonly phase: "opened";
}

/** Moment built after states are read and a still-registered session's told view is known. */
export interface Stated {
  readonly phase: "stated";
}

/** Moment built after the view is seeded. */
export interface Seeded {
  readonly phase: "seeded";
}

/** Moment built after the registration header is read. */
export interface Headed {
  readonly phase: "headed";
}

/** Moment built for a fresh session after the parked registration is taken up. */
export interface Resumed {
  readonly phase: "resumed";
}

/** Final registration moment. */
export interface Closing {
  readonly phase: "closing";
}

export type AtRegistration<V> =
  | { readonly at: "opened"; readonly next: Step<Opened, V> }
  | { readonly at: "stated"; readonly next: Step<Stated, V> }
  | { readonly at: "seeded"; readonly next: Step<Seeded, V> }
  | { readonly at: "headed"; readonly next: Step<Headed, V> }
  | { readonly at: "resumed"; readonly next: Step<Resumed, V> }
  | { readonly at: "closing"; readonly next: Step<Closing, V> }
  | { readonly at: "take-up" }
  | { readonly kept: string };
