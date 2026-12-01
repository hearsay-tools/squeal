import { describe, expect, it } from "vitest";
import { createDelivery } from "../../../src/core/delivery/delivery.js";
import {
  recordTestCommandDenied,
  testCommandDenied,
  testCommandDeniedMetaKey,
} from "../../../src/core/delivery/test-command-denied.js";
import type { Consumer } from "../../../src/core/types/delivery.js";
import { freshStore, WT } from "../../state/helpers.js";
import { fixedStatus } from "../fakes.js";
import { traced } from "../trace-store.js";

/*
 * Row 005-138, review `told-end` B1: what a registration at a session start costs for the
 * test-command deny. With no deny stored it is one read of the row. With one stored it is that
 * read and then the row's ordinary write, which lists the registered consumers and reads the row
 * again (`writeSlot`'s one rule for every per-session row, design decision 7): the reset is a
 * conditional clear like `leaving`'s, not a second way to write a row.
 */

const C1: Consumer = { worktreeId: WT, sessionId: "s1", agentId: "main" };
const OTHER: Consumer = { worktreeId: WT, sessionId: "s2", agentId: "main" };
const options = { status: fixedStatus(), now: () => 10_000 };

/** The trace between the `leaving` step and the states read: the deny's step in the opened phase. */
function denyStep(trace: readonly string[]): string[] {
  const from = trace.indexOf("meta.get leaving");
  const to = trace.indexOf("sql select known_states");
  return trace.slice(from + 1, to);
}

describe("the test-command deny at a registration at a session start (row 005-138)", () => {
  it("reads the row once and writes nothing when no deny is stored", async () => {
    const raw = freshStore();
    await createDelivery(raw, options).register(C1, { atStart: true });
    const { store, trace } = traced(raw);

    await createDelivery(store, options).register(C1, { atStart: true });

    expect(denyStep(trace)).toEqual(["meta.get testCommandDenied"]);
    expect(raw.meta.get(testCommandDeniedMetaKey(WT))).toBeNull();
  });

  it("clears a stored deny with the row's ordinary write, and keeps another session's", async () => {
    const raw = freshStore();
    await createDelivery(raw, options).register(C1, { atStart: true });
    await createDelivery(raw, options).register(OTHER, { atStart: true });
    raw.transaction(() => {
      recordTestCommandDenied(raw, C1, 0);
      recordTestCommandDenied(raw, OTHER, 0);
    });
    const { store, trace } = traced(raw);

    await createDelivery(store, options).register(C1, { atStart: true });

    expect(denyStep(trace)).toEqual([
      "meta.get testCommandDenied",
      "consumers.list",
      "meta.get testCommandDenied",
      "meta.set testCommandDenied",
    ]);
    expect(testCommandDenied(raw, C1)).toBe(false);
    expect(raw.meta.get(testCommandDeniedMetaKey(WT))).toBe('{"s2\\nmain":0}');
  });

  it("does not read the row at a registration that is not a session start", async () => {
    const raw = freshStore();
    await createDelivery(raw, options).register(C1, { atStart: true });
    raw.transaction(() => recordTestCommandDenied(raw, C1, 0));
    const { store, trace } = traced(raw);

    await createDelivery(store, options).register(C1, { inTurn: true });

    expect(trace.filter((line) => line.includes("testCommandDenied"))).toEqual([]);
    expect(testCommandDenied(raw, C1)).toBe(true);
  });
});
