import { describe, expect, it } from "vitest";
import {
  collectParked,
  type Departure,
  departed,
  expired,
} from "../../../src/core/delivery/session-rows/at-end.js";
import { endRows } from "../../../src/core/delivery/session-rows/end-walk.js";
import { writeRow } from "../../../src/core/delivery/session-rows/io.js";
import { SESSION_ROWS } from "../../../src/core/delivery/session-rows/list.js";
import {
  defineRow,
  type ListedRow,
  type OwnRow,
  type SessionRow,
} from "../../../src/core/delivery/session-rows/row.js";
import { slot } from "../../../src/core/delivery/slots.js";
import { START_IDLE } from "../../../src/core/delivery/turn.js";
import { recordRegisteredKeys } from "../../../src/core/state/before-edits.js";
import type { Consumer } from "../../../src/core/types/delivery.js";
import { type SessionRowName, type Store, worktreeMetaKey } from "../../../src/core/types/store.js";
import { CONSUMER_EXPIRY_MS } from "../../../src/core/types/store-records.js";
import { freshStore, WT } from "../../state/helpers.js";
import { traced } from "../trace-store.js";

/*
 * Row 005-135 (`docs/specifications/005-agent-adoption/tasks/wave-35.md`):
 * pins the exact list of rows `endRows` clears, in order, for both a drop and
 * the 12-hour expiry, and verifies that two rows claiming the same parked field
 * fail.
 */

const C1: Consumer = { worktreeId: WT, sessionId: "s1", agentId: "main" };
const T0 = 10_000;
const T1 = T0 + 1_000;

const EXPECTED_DROP_CLEARED_ORDER: readonly SessionRowName[] = [
  "livenessTold",
  "revisionTold",
  "slowTierTold",
  "groupTiersTold",
  "commitTold",
  "countsOwed",
  "holdTold",
  "turn",
  "harnessProcess",
  "consumerVersion",
  "edits",
  "editsLate",
  "uncoveredTold",
  "registrationOwed",
  "stopWait",
  "leaving",
  "viewMark",
  "testCommandDenied",
];

const EXPECTED_EXPIRE_CLEARED_ORDER: readonly SessionRowName[] = [
  "livenessTold",
  "revisionTold",
  "slowTierTold",
  "groupTiersTold",
  "commitTold",
  "countsOwed",
  "holdTold",
  "turn",
  "harnessProcess",
  "consumerVersion",
  "edits",
  "editsLate",
  "uncoveredTold",
  "registrationOwed",
  "stopWait",
  "leaving",
  "viewMark",
  "registeredKeys",
  "testCommandDenied",
];

type SlotRowName = Exclude<SessionRowName, "registeredLeft" | "registeredKeys">;

const SLOT_SAMPLES: Readonly<Record<SlotRowName, unknown>> = {
  livenessTold: { state: "validating", notes: [] },
  revisionTold: 4,
  slowTierTold: "[1,1,0,0,4,null]",
  groupTiersTold: '[["e2e","waiting"]]',
  commitTold: "abc1234",
  countsOwed: true,
  holdTold: [{ id: "merge", ended: { cause: "merge" } }],
  turn: START_IDLE,
  harnessProcess: { pid: 101, startTime: 10, pidNamespace: "pid:[1]" },
  consumerVersion: "0.1.712",
  edits: { since: 2, said: true },
  editsLate: 2,
  uncoveredTold: ["src/orphan.ts"],
  registrationOwed: { primer: true },
  stopWait: { registeredAt: T0, "claude-code": "0.1.712" },
  leaving: { at: T0 + 500 },
  viewMark: { mark: 1, at: T0 },
  registered: { since: 1, gaps: [] },
  testCommandDenied: 2,
};

function isSlotRow(row: ListedRow): row is Exclude<ListedRow, OwnRow<SessionRowName>> {
  return "parse" in row;
}

function seedEverySlotRow(store: Store): void {
  store.consumers.register(C1, T0);
  store.transaction(() => {
    for (const row of SESSION_ROWS) {
      if (!isSlotRow(row)) continue;
      const typed = row as SessionRow<unknown, unknown>;
      writeRow(store, C1, typed, SLOT_SAMPLES[row.name as SlotRowName]);
    }
    recordRegisteredKeys(store, WT, slot(C1), { resumed: false, kept: new Set([slot(C1)]) });
  });
}

function clearedMetaSets(trace: readonly string[]): string[] {
  return trace
    .filter((entry) => entry.startsWith("meta.set "))
    .map((entry) => entry.slice("meta.set ".length));
}

describe("endRows walk over SESSION_ROWS (row 005-135)", () => {
  it("clears the expected rows in exact list order for a drop", () => {
    const raw = freshStore();
    seedEverySlotRow(raw);
    const { store, trace } = traced(raw);

    let cleared: string[] = [];
    let endTrace: string[] = [];
    store.transaction(() => {
      const departure = departed(store, C1, T1);
      const start = trace.length;
      endRows(departure);
      endTrace = trace.slice(start);
      cleared = clearedMetaSets(endTrace);
    });

    expect(cleared).toEqual(EXPECTED_DROP_CLEARED_ORDER);
    // `edits`'s post-clear prune reads `rekeyed` after `editsLate` and before `uncoveredTold`.
    const editsLateIdx = endTrace.indexOf("meta.set editsLate");
    const pruneIdx = endTrace.indexOf("meta.get rekeyed");
    const uncoveredIdx = endTrace.indexOf("meta.get uncoveredTold");
    expect(editsLateIdx).toBeGreaterThan(-1);
    expect(pruneIdx).toBeGreaterThan(editsLateIdx);
    expect(uncoveredIdx).toBeGreaterThan(pruneIdx);
  });

  it("clears the expected rows in exact list order for the 12-hour expiry", () => {
    const raw = freshStore();
    seedEverySlotRow(raw);
    const { store, trace } = traced(raw);

    let cleared: string[] = [];
    store.transaction(() => {
      const gone = store.consumers.expire(T0 + CONSUMER_EXPIRY_MS + 1);
      expect(gone).toEqual([C1]);
      const start = trace.length;
      endRows(expired(store, C1));
      cleared = clearedMetaSets(trace.slice(start));
    });

    expect(cleared).toEqual(EXPECTED_EXPIRE_CLEARED_ORDER);
  });

  it("collects parked fields from SESSION_ROWS without collision", () => {
    const store = freshStore();
    seedEverySlotRow(store);

    expect(collectParked(store, C1)).toEqual({
      said: true,
      editsSince: 2,
      uncovered: ["src/orphan.ts"],
    });
  });

  it("fails when a row's end.parks claims a field another row already parks", () => {
    const store = freshStore();
    seedEverySlotRow(store);

    const dupSaid = defineRow({
      name: "livenessTold",
      key: (wt) => worktreeMetaKey("livenessTold", wt),
      parse: (stored) => stored,
      stored: (value) => value,
      clear: "write",
      registration: { kept: "a test row" },
      tell: { as: "outside", writer: "a test row" },
      end: {
        clears: true,
        parks: () => ({ said: true }),
      },
    });

    const dupUncovered = defineRow({
      name: "leaving",
      key: (wt) => worktreeMetaKey("leaving", wt),
      parse: (stored) => stored,
      stored: (value) => value,
      clear: "if-present",
      registration: { kept: "a test row" },
      tell: { as: "outside", writer: "a test row" },
      end: {
        clears: true,
        parks: () => ({ uncovered: ["src/extra.ts"] }),
      },
    });

    expect(() =>
      store.transaction(() => departed(store, C1, T1, [...SESSION_ROWS, dupSaid])),
    ).toThrow(/parked field "said".*"edits".*"livenessTold"/);

    expect(() =>
      store.transaction(() => departed(store, C1, T1, [...SESSION_ROWS, dupUncovered])),
    ).toThrow(/parked field "uncovered".*"uncoveredTold".*"leaving"/);
  });

  it("cannot construct a Departure outside at-end.ts without a cast", () => {
    const store = freshStore();
    // @ts-expect-error Departure carries a module-private unique symbol brand
    const forged: Departure = { moment: "departure", kind: "expire", store, consumer: C1 };
    expect(forged.moment).toBe("departure");
  });
});
