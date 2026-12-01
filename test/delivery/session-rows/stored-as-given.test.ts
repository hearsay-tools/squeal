import { describe, expect, it } from "vitest";
import { editsRow } from "../../../src/core/delivery/edits.js";
import { harnessProcessRow } from "../../../src/core/delivery/harness-process.js";
import { editsLateRow } from "../../../src/core/delivery/late.js";
import { isLeaving, leavingMetaKey, leavingRow } from "../../../src/core/delivery/leaving.js";
import { livenessToldRow } from "../../../src/core/delivery/liveness.js";
import { registrationOwedRow } from "../../../src/core/delivery/registration-owed.js";
import { slot } from "../../../src/core/delivery/slots.js";
import {
  testCommandDenied,
  testCommandDeniedMetaKey,
} from "../../../src/core/delivery/test-command-denied.js";
import { readTurn, resumeTurn, startTurn } from "../../../src/core/delivery/turn.js";
import {
  recordViewMark,
  viewMarkMetaKey,
  viewMarkRow,
} from "../../../src/core/delivery/view-mark.js";
import { stopWaitRow } from "../../../src/core/slow/stop-wait.js";
import type { Consumer } from "../../../src/core/types/delivery.js";
import type { Store } from "../../../src/core/types/store.js";
import { freshStore, WT } from "../../state/helpers.js";

/*
 * Review 0.1.712 (row 005-134), B1 and B2: a row writes the value its writer was given, bytes
 * and key order included, and a slot that is present counts as present also when this release
 * cannot read its value.
 */

const C1: Consumer = { worktreeId: WT, sessionId: "s1", agentId: "main" };

function registered(): Store {
  const store = freshStore();
  store.consumers.register(C1, 1);
  return store;
}

/** `value` as the only slot of a row, as `writeSlot` stores it. */
const rowOf = (value: unknown) => JSON.stringify({ [slot(C1)]: value });

describe("a row stores the value as its writer gave it (review 0.1.712 B2)", () => {
  it("keeps the key order of a view mark built with `at` first", () => {
    const store = registered();
    const mark = { at: 1000, mark: 7 };
    store.transaction(() => recordViewMark(store, C1, mark));
    expect(store.meta.get(viewMarkMetaKey(WT))).toBe(rowOf(mark));
    expect(store.meta.get(viewMarkMetaKey(WT))).toBe('{"s1\\nmain":{"at":1000,"mark":7}}');
  });

  it("hands an object value to the store unchanged, for every row that stores an object", () => {
    const process = { pid: 7, startTime: 9, pidNamespace: "pid:[1]" };
    const cases: readonly (readonly [string, unknown, unknown])[] = [
      ["viewMark", viewMarkRow.stored({ at: 2, mark: 1 }), { at: 2, mark: 1 }],
      ["edits", editsRow.stored({ said: true, since: 3 }), { said: true, since: 3 }],
      ["registrationOwed", registrationOwedRow.stored({ primer: true }), { primer: true }],
      ["leaving", leavingRow.stored({ at: 5 }), { at: 5 }],
      ["editsLate", editsLateRow.stored({ ended: 4 }), { ended: 4 }],
      ["harnessProcess", harnessProcessRow.stored(process), process],
      [
        "stopWait",
        stopWaitRow.stored({ registeredAt: 1, codex: "1" }),
        { registeredAt: 1, codex: "1" },
      ],
      ["livenessTold", livenessToldRow.stored({ startingSince: 6 }), { startingSince: 6 }],
    ];
    for (const [name, stored, given] of cases) {
      // Compared as text: `toEqual` does not see a changed key order.
      expect(JSON.stringify(stored), name).toBe(JSON.stringify(given));
    }
  });
});

describe("a present slot this release cannot read is still present (review 0.1.712 B1)", () => {
  it("reads an unreadable leaving mark as leaving, and a resumed turn clears it", () => {
    const store = registered();
    store.transaction(() => startTurn(store, C1));
    store.meta.set(leavingMetaKey(WT), rowOf(true));
    expect(isLeaving(store, C1)).toBe(true);

    resumeTurn(store, C1);

    expect(readTurn(store, C1).turn).toBe("in-turn");
    expect(isLeaving(store, C1)).toBe(false);
    expect(store.meta.get(leavingMetaKey(WT))).toBe("{}");
  });

  it("reads an unreadable test-command deny as a deny", () => {
    const store = registered();
    expect(testCommandDenied(store, C1)).toBe(false);
    store.meta.set(testCommandDeniedMetaKey(WT), rowOf(true));
    expect(testCommandDenied(store, C1)).toBe(true);
  });
});
