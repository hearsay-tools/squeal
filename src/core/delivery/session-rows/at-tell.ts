import type { AbsolutePath, EpochMs } from "../../types/common.js";
import type { Consumer, Delta, TurnState } from "../../types/delivery.js";
import type { StatusHeader } from "../../types/status.js";
import type { Store } from "../../types/store.js";
import type { Next, Step } from "./row.js";

/*
 * Tell-pass moments, their builders, and `AtTell` declaration type (rows 005-134, 005-137).
 * Each moment is branded with a non-exported unique symbol so only its builder in this
 * module can construct one.
 */

const HEARD: unique symbol = Symbol("tell:heard");
const CARRIED: unique symbol = Symbol("tell:carried");
const SILENT: unique symbol = Symbol("tell:silent");
const SPOKEN: unique symbol = Symbol("tell:spoken");

/** Moment built after registered and revision checks, for a heard-from consumer. */
export interface Heard {
  readonly [HEARD]: true;
  readonly moment: "heard";
  readonly store: Store;
  readonly consumer: Consumer;
  readonly stop: boolean;
}

/** Moment built on a delivery that carries liveness. */
export interface Carried {
  readonly [CARRIED]: true;
  readonly moment: "carried";
  readonly store: Store;
  readonly consumer: Consumer;
  readonly at: EpochMs;
  readonly stop: boolean;
  readonly commonDir: AbsolutePath | undefined;
}

/** Moment built after `consumers.touch` when the delivery stays silent. */
export interface Silent {
  readonly [SILENT]: true;
  readonly moment: "silent";
  readonly silent: true;
  readonly store: Store;
  readonly consumer: Consumer;
  readonly trim: TurnState | null;
}

/** Moment built after `consumers.touch` when the delivery speaks. */
export interface Spoken {
  readonly [SPOKEN]: true;
  readonly moment: "spoken";
  readonly silent: false;
  readonly store: Store;
  readonly consumer: Consumer;
  readonly at: EpochMs;
  readonly stop: boolean;
  readonly idle: boolean;
}

/** Builds a `Heard` moment after registered and revision checks, for a heard-from consumer. */
export function heard(
  store: Store,
  consumer: Consumer,
  options: { readonly stop: boolean },
): Heard {
  return {
    [HEARD]: true,
    moment: "heard",
    store,
    consumer,
    stop: options.stop,
  };
}

/** Builds a `Carried` moment only when the delivery carries liveness; `null` otherwise. */
export function carried(
  store: Store,
  consumer: Consumer,
  options: {
    readonly liveness: boolean;
    readonly at: EpochMs;
    readonly stop: boolean;
    readonly commonDir: AbsolutePath | undefined;
  },
): Carried | null {
  if (!options.liveness) return null;
  return {
    [CARRIED]: true,
    moment: "carried",
    store,
    consumer,
    at: options.at,
    stop: options.stop,
    commonDir: options.commonDir,
  };
}

/**
 * Touches `consumer` when heard from or delivering (rule 39), then returns either
 * `Silent` (carrying the waiter's trimmed turn) or `Spoken`.
 */
export function touched(
  store: Store,
  consumer: Consumer,
  options: {
    readonly at: EpochMs;
    readonly heardFrom: boolean;
    readonly delivered: boolean;
    readonly idle: boolean;
    readonly stop: boolean;
    readonly trim: TurnState | null;
  },
): Silent | Spoken {
  if (options.heardFrom || options.delivered) {
    store.consumers.touch(consumer, options.at, options.delivered);
  }
  if (!options.delivered) {
    return {
      [SILENT]: true,
      moment: "silent",
      silent: true,
      store,
      consumer,
      trim: options.trim,
    };
  }
  return {
    [SPOKEN]: true,
    moment: "spoken",
    silent: false,
    store,
    consumer,
    at: options.at,
    stop: options.stop,
    idle: options.idle,
  };
}

export type AtTell<V, C> =
  | {
      readonly as: "state";
      readonly heard?: Step<Heard, V>;
      readonly silent?: Step<Silent, V>;
      readonly spoken?: Step<Spoken, V>;
    }
  | {
      readonly as: "gated";
      readonly probe: (at: Carried, told: () => V) => C | null;
      readonly actsAtStop: (change: C) => boolean;
      readonly next: (change: C) => Next<V>;
      readonly part: (change: C, shown: StatusHeader) => Partial<Delta>;
    }
  | {
      readonly as: "news";
      readonly probe: (
        at: Carried,
        told: () => V,
      ) => { readonly news: C } | { readonly silently: Next<V> } | null;
      readonly next: (news: C, at: Spoken) => Next<V>;
      readonly part: (news: C) => Partial<Delta>;
    }
  | {
      readonly as: "header";
      readonly from: "live" | "shown";
      readonly changed: (header: StatusHeader, told: () => V) => C | null;
      readonly records: "spoken" | "changed" | "changed-or-stop";
      readonly next: (header: StatusHeader) => Next<V>;
      readonly part?: (change: C, at: Spoken) => Partial<Delta>;
    }
  | { readonly as: "hand"; readonly step: "plan" | "notes" }
  | { readonly as: "outside"; readonly writer: string };
