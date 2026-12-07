import { describe, expect, it } from "vitest";
import {
  addCommandHold,
  type CommandHoldEntry,
  clearLocalCommandHolds,
  commandHoldMetaKey,
  readCommandHolds,
  setCommandHoldPlacement,
} from "../../src/core/scheduler/hold-rows.js";
import type { EpochMs } from "../../src/core/types/common.js";
import { fakeCommonDir, open } from "../store/helpers.js";

/*
 * Row 030-03 (spec 030 D6.2, D7.3): a command hold records where its command
 * runs, and `squeal start` keeps a live remote `exec` hold while it clears
 * every local one and every remote one whose holder ended.
 */

function entry(token: string, extra: Partial<CommandHoldEntry> = {}): CommandHoldEntry {
  return {
    token,
    since: 1_000 as EpochMs,
    until: 9_000 as EpochMs,
    command: `run ${token}`,
    wrapper: null,
    child: null,
    ...extra,
  };
}

describe("command hold placement (row 030-03)", () => {
  it("records remote with its machine, and local without one; a gone entry is not written", () => {
    const store = open(fakeCommonDir());
    addCommandHold(store, "w", entry("a"));
    addCommandHold(store, "w", entry("b"));
    expect(setCommandHoldPlacement(store, "w", "a", "remote", "vm-1")).toBe(true);
    expect(setCommandHoldPlacement(store, "w", "b", "local", "ignored")).toBe(true);
    expect(setCommandHoldPlacement(store, "w", "c", "remote", "vm-2")).toBe(false);
    expect(readCommandHolds(store, "w")).toEqual([
      entry("a", { placement: "remote", remoteMachineId: "vm-1" }),
      entry("b", { placement: "local" }),
    ]);
    // Placed local again: the machine id goes with the remote placement.
    setCommandHoldPlacement(store, "w", "a", "local");
    expect(readCommandHolds(store, "w")[0]).toEqual(entry("a", { placement: "local" }));
  });

  it("reads an entry from before 030 unplaced, and drops an unknown placement but keeps the hold", () => {
    const store = open(fakeCommonDir());
    const odd = { ...entry("x"), placement: "moon", remoteMachineId: "vm-9" };
    store.meta.set(commandHoldMetaKey("w"), JSON.stringify({ v: 1, entries: [entry("o"), odd] }));
    expect(readCommandHolds(store, "w")).toEqual([entry("o"), entry("x")]);
  });

  it("clears local and ended remote holds, and keeps a live remote exec hold", () => {
    const store = open(fakeCommonDir());
    addCommandHold(store, "w", entry("local", { placement: "local" }));
    addCommandHold(store, "w", entry("unplaced"));
    addCommandHold(store, "w", entry("live", { placement: "remote", remoteMachineId: "vm" }));
    addCommandHold(store, "w", entry("gone", { placement: "remote", remoteMachineId: "vm" }));
    const asked: string[] = [];
    const { cleared, kept } = clearLocalCommandHolds(store, "w", (e) => {
      asked.push(e.token);
      return e.token === "gone";
    });
    expect(cleared.map((e) => e.token)).toEqual(["local", "unplaced", "gone"]);
    expect(kept.map((e) => e.token)).toEqual(["live"]);
    // Only a remote hold's holder is judged.
    expect(asked).toEqual(["live", "gone"]);
    expect(readCommandHolds(store, "w").map((e) => e.token)).toEqual(["live"]);
  });

  it("removes the row once nothing is kept, and writes nothing when nothing is cleared", () => {
    const store = open(fakeCommonDir());
    addCommandHold(store, "w", entry("live", { placement: "remote", remoteMachineId: "vm" }));
    const before = store.meta.get(commandHoldMetaKey("w"));
    expect(clearLocalCommandHolds(store, "w", () => false)).toEqual({
      cleared: [],
      kept: [entry("live", { placement: "remote", remoteMachineId: "vm" })],
    });
    expect(store.meta.get(commandHoldMetaKey("w"))).toBe(before);
    expect(clearLocalCommandHolds(store, "w", () => true).kept).toEqual([]);
    expect(store.meta.get(commandHoldMetaKey("w"))).toBeNull();
  });
});
