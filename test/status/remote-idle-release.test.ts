import { describe, expect, it } from "vitest";
import { idleReleasedLine, remoteLines } from "../../src/core/status/remote-status.js";

/*
 * Spec 026 D17.1 (row 026-46): after the idle sleep let a shared machine's
 * lease go, status prints the daemon's line as it is, not as `Remote: ...`.
 */

describe("the idle release in status (spec 026 D17.1)", () => {
  it("prints the idle release's line as it is, and any other summary after Remote:", () => {
    const line = idleReleasedLine(5);
    expect(line).toBe("remote machine released after 5 min idle; the next run claims one");
    expect(remoteLines({ remote: line })).toEqual([line]);
    expect(remoteLines({ remote: "agent37 i1: awake; background runs of vitest" })).toEqual([
      "Remote: agent37 i1: awake; background runs of vitest",
    ]);
    expect(remoteLines({})).toEqual([]);
  });
});
