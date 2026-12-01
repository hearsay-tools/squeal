import type { Delta } from "../../types/delivery.js";
import type { StatusHeader } from "../../types/status.js";
import type { Next, Step } from "./row.js";

/*
 * Tell-pass moments and `AtTell` declaration type (row 005-134).
 * Plain moment interfaces for now; row 005-137 adds their fields, brands and builders.
 */

/** Moment built after registered and revision checks, for a heard-from consumer. */
export interface Heard {
  readonly moment: "heard";
}

/** Moment built on a delivery that carries liveness. */
export interface Carried {
  readonly moment: "carried";
}

/** Moment built after `consumers.touch` when the delivery stays silent. */
export interface Silent {
  readonly moment: "silent";
}

/** Moment built after `consumers.touch` when the delivery speaks. */
export interface Spoken {
  readonly moment: "spoken";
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
