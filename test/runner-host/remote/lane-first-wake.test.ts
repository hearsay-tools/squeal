import { describe, expect, it } from "vitest";
import { REF, setup, until } from "./lane-fixture.js";

/*
 * Spec 026 D14.7 (row 026-44): a lane made while its remote is dormant
 * (`eager: false`) connects at its wake (`connectNow`) or at its first
 * planning call. Under `planning: "remote"` the first wake's planning waits
 * for that connect instead of starting a runner host here; only a refused
 * or failed connect goes to `whenLost`: `local` plans here, `not-run`
 * rejects the call and leaves the files unknown.
 */

const REMOTE = { planning: "remote" as const, lanes: ["edit", "background"] as const };
const MISSING = "tests need python3; not found on PATH there";

describe("the first wake of a dormant lane (spec 026 D14.7)", () => {
  it("connects only at the wake, once, and plans there with no call here", async () => {
    const s = await setup({ ...REMOTE, eager: false });
    expect(s.connects, "no connect while dormant").toHaveLength(0);
    s.lane.connectNow();
    s.lane.connectNow();
    await until(() => s.connects.length === 1);
    expect(await s.lane.testFiles()).toEqual([REF]);
    expect(s.connects).toHaveLength(1);
    expect(s.localCalls).toEqual([]);
  });

  it("a first planning call waits for the connect it starts; no runner host here", async () => {
    const s = await setup({ ...REMOTE, eager: false });
    const listed = s.lane.testFiles();
    await until(() => s.connects.length === 1);
    expect(await listed).toEqual([REF]);
    expect(await s.lane.environment()).toHaveLength(1);
    expect(s.localCalls).toEqual([]);
  });

  it('a refused connect plans here under whenLost "local" only', async () => {
    const local = await setup({ ...REMOTE, eager: false, refusal: MISSING });
    expect(await local.lane.affected(["src/a.ts"])).toEqual({ direct: [REF], transitive: [] });
    expect(local.localCalls).toEqual(["affected src/a.ts"]);

    const notRun = await setup({ ...REMOTE, eager: false, refusal: MISSING, whenLost: "not-run" });
    await expect(notRun.lane.testFiles()).rejects.toThrow(
      /not planned here \(whenLost "not-run"\)/,
    );
    expect(notRun.localCalls).toEqual([]);
  });
});
