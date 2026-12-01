import type { ToldLiveness } from "../../presence/told.js";
import { checkIdentity } from "../../state/derive.js";
import type { EpochMs } from "../../types/common.js";
import type { Consumer, RegisterOptions, ViewEntry } from "../../types/delivery.js";
import type { KnownState } from "../../types/state.js";
import type { StatusHeader } from "../../types/status.js";
import type { Store } from "../../types/store.js";
import type { HarnessProcess } from "../../types/store-records.js";
import type { Resumed as ParkedResumed, ResumedBrand } from "../registered.js";
import type { Step } from "./row.js";

/*
 * Registration phase moments, their branded builders and `AtRegistration`
 * declaration type (row 005-136). Each moment carries a private `unique symbol`
 * brand so only its builder (or `takeUp` in `registered.ts` for `Resumed`) can
 * construct it.
 */

const OPENED: unique symbol = Symbol("registration:opened");
const STATED: unique symbol = Symbol("registration:stated");
const SEEDED: unique symbol = Symbol("registration:seeded");
const HEADED: unique symbol = Symbol("registration:headed");
const CLOSING: unique symbol = Symbol("registration:closing");

interface RegistrationBase {
  readonly store: Store;
  readonly consumer: Consumer;
  readonly at: EpochMs;
  /** Whether `consumer` was already registered before `consumers.register` ran. */
  readonly still: boolean;
  readonly options: RegisterOptions;
}

/** Moment built after `consumers.register`. */
export interface Opened extends RegistrationBase {
  readonly [OPENED]: true;
  readonly phase: "opened";
}

/** Moment built after states are read and a still-registered session's told view is known. */
export interface Stated extends RegistrationBase {
  readonly [STATED]: true;
  readonly phase: "stated";
  readonly states: readonly KnownState[];
  readonly reportsNewFailure: boolean;
}

/** Moment built after the view is seeded. */
export interface Seeded extends RegistrationBase {
  readonly [SEEDED]: true;
  readonly phase: "seeded";
  readonly states: readonly KnownState[];
  readonly reportsNewFailure: boolean;
  readonly mark: number | null;
}

/** Moment built after the registration header is read. */
export interface Headed extends RegistrationBase {
  readonly [HEADED]: true;
  readonly phase: "headed";
  readonly states: readonly KnownState[];
  readonly reportsNewFailure: boolean;
  readonly mark: number | null;
  readonly header: StatusHeader;
  readonly told: ToldLiveness | null;
}

/** Moment built only by `takeUp` (`registered.ts`), for a fresh session after the parked registration is taken up. */
export interface Resumed extends RegistrationBase, ResumedBrand {
  readonly phase: "resumed";
  readonly states: readonly KnownState[];
  readonly reportsNewFailure: boolean;
  readonly mark: number | null;
  readonly header: StatusHeader;
  readonly told: ToldLiveness | null;
  readonly resumed: ParkedResumed | null;
}

/** Final registration moment. */
export interface Closing extends RegistrationBase {
  readonly [CLOSING]: true;
  readonly phase: "closing";
  readonly states: readonly KnownState[];
  readonly reportsNewFailure: boolean;
  readonly mark: number | null;
  readonly header: StatusHeader;
  readonly told: ToldLiveness | null;
  /**
   * The delivery's options, as given: a closing row reads `harnessProcess` and `squealVersion`
   * from it at its own step, and calls `harnessProcess` on it (review 0.1.715).
   */
  readonly delivery: ClosingOptions;
}

/** What the closing rows read of the delivery's options, each at its step. */
export interface ClosingOptions {
  readonly harnessProcess?: () => HarnessProcess | null;
  readonly squealVersion?: string | null;
}

/** Any phase moment `registerRows` walks. */
export type RegistrationMoment = Opened | Stated | Seeded | Headed | Resumed | Closing;

export type AtRegistration<V> =
  | { readonly at: "opened"; readonly next: Step<Opened, V> }
  | { readonly at: "stated"; readonly next: Step<Stated, V> }
  | { readonly at: "seeded"; readonly next: Step<Seeded, V> }
  | { readonly at: "headed"; readonly next: Step<Headed, V> }
  | { readonly at: "resumed"; readonly next: Step<Resumed, V> }
  | { readonly at: "closing"; readonly next: Step<Closing, V> }
  | { readonly at: "take-up" }
  | { readonly kept: string };

/** Builds `Opened` after `consumers.register`, carrying `still` read before it. */
export function opened(
  store: Store,
  consumer: Consumer,
  init: {
    readonly at: EpochMs;
    readonly still: boolean;
    readonly options: RegisterOptions;
  },
): Opened {
  return {
    [OPENED]: true,
    phase: "opened",
    store,
    consumer,
    at: init.at,
    still: init.still,
    options: init.options,
  };
}

/** Builds `Stated` from `Opened`, `states` and the `toldView` read before `consumers.register`. */
export function stated(
  prev: Opened,
  states: readonly KnownState[],
  toldView: readonly ViewEntry[] | null,
): Stated {
  return {
    [STATED]: true,
    phase: "stated",
    store: prev.store,
    consumer: prev.consumer,
    at: prev.at,
    still: prev.still,
    options: prev.options,
    states,
    reportsNewFailure: prev.still && toldView !== null && reportsNewFailure(toldView, states),
  };
}

/** Builds `Seeded` from `Stated` and the registration seed's birth `mark`. */
export function seeded(prev: Stated, mark: number | null): Seeded {
  return {
    [SEEDED]: true,
    phase: "seeded",
    store: prev.store,
    consumer: prev.consumer,
    at: prev.at,
    still: prev.still,
    options: prev.options,
    states: prev.states,
    reportsNewFailure: prev.reportsNewFailure,
    mark,
  };
}

/** Builds `Headed` from `Seeded`, the registration `header` and its `told` start. */
export function headed(prev: Seeded, header: StatusHeader, told: ToldLiveness | null): Headed {
  return {
    [HEADED]: true,
    phase: "headed",
    store: prev.store,
    consumer: prev.consumer,
    at: prev.at,
    still: prev.still,
    options: prev.options,
    states: prev.states,
    reportsNewFailure: prev.reportsNewFailure,
    mark: prev.mark,
    header,
    told,
  };
}

/** Builds `Closing` from `Headed` and the delivery options closing rows read lazily. */
export function closing(prev: Headed, options: ClosingOptions): Closing {
  return {
    [CLOSING]: true,
    phase: "closing",
    store: prev.store,
    consumer: prev.consumer,
    at: prev.at,
    still: prev.still,
    options: prev.options,
    states: prev.states,
    reportsNewFailure: prev.reportsNewFailure,
    mark: prev.mark,
    header: prev.header,
    told: prev.told,
    delivery: options,
  };
}

/**
 * Whether `states` hold a failing check that `view`, what the consumer was told, does not hold
 * as failing (review 0.1.538 B1). A failure the view already holds is not new, whatever its
 * diagnostic: an unchanged known failure ends no late state.
 */
function reportsNewFailure(view: readonly ViewEntry[], states: readonly KnownState[]): boolean {
  const failing = new Set(
    view.filter((v) => v.outcome === "fail").map((v) => checkIdentity(v.check)),
  );
  return states.some((s) => s.outcome === "fail" && !failing.has(checkIdentity(s.check)));
}
