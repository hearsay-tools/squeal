import { describe, expect, it } from "vitest";
import { CommitDesk } from "../../src/core/daemon/commit-desk.js";
import { parseRequest } from "../../src/core/daemon/protocol.js";
import type { CommitWakeRequest } from "../../src/core/types/commit-ask.js";

/*
 * Row 023-94 (issue #329): `commit-wake`, its own request beside
 * `commit-ask` and `commit-read`. The socket thread forwards it to the main
 * thread and answers its number at once; a read says how many wakes ended,
 * as the main thread's snapshot counts them. It carries nothing, so no ask
 * is kept and nothing is selected.
 */

describe("commit-wake on a commit daemon's socket (row 023-94)", () => {
  it("parses with nothing to carry", () => {
    expect(parseRequest('{"type":"commit-wake"}')).toEqual({ type: "commit-wake" });
  });

  it("forwards each wake and answers its number; a read says how many ended", () => {
    const asks: unknown[] = [];
    const wakes: CommitWakeRequest[] = [];
    const desk = new CommitDesk(
      (request) => asks.push(request),
      (request) => wakes.push(request),
    );
    expect(desk.wake()).toMatchObject({ ok: true, type: "commit-wake", wake: 1 });
    expect(desk.wake()).toMatchObject({ wake: 2 });
    expect(wakes).toEqual([{ type: "commit-wake" }, { type: "commit-wake" }]);
    expect(asks, "a wake keeps no ask").toEqual([]);
    expect(desk.read({ type: "commit-read" })).not.toHaveProperty("wakesEnded");

    desk.set({ setup: { phase: "ready" }, asks: [], wakesEnded: 1 });
    const read = desk.read({ type: "commit-read" });
    expect(read).toMatchObject({ wakesEnded: 1, asks: [] });
  });
});
