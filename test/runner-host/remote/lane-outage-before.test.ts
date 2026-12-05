import { describe, expect, it } from "vitest";
import { REPORT } from "../fake-channel.js";
import { background, REF, setup, until } from "./lane-fixture.js";

/*
 * Row 026-108 S2 (#352): a lane's recovery (`onRecovered`) follows an
 * outage it saw itself, never its first connect (row 026-30). A daemon that
 * starts after its predecessor's outage left files not run tells the lane
 * so (`outageBefore`): its first ready connect then calls `onRecovered`
 * too, once; a later ready connect does not read it again.
 */

describe("an earlier daemon's outage at the first ready connect (row 026-108 S2)", () => {
  it("calls onRecovered once at the first ready connect when the store holds one", async () => {
    let recovered = 0;
    let reads = 0;
    const s = await setup({
      whenLost: "not-run",
      onRecovered: () => recovered++,
      outageBefore: () => {
        reads++;
        return true;
      },
    });
    expect(s.lane.report()).toMatchObject({ state: "ready" });
    expect(recovered).toBe(1);
    expect(reads).toBe(1);
  });

  it("calls nothing when the store holds none", async () => {
    let recovered = 0;
    const s = await setup({
      whenLost: "not-run",
      onRecovered: () => recovered++,
      outageBefore: () => false,
    });
    expect(s.lane.report()).toMatchObject({ state: "ready" });
    expect(recovered).toBe(0);
  });

  it("is not read again at a later ready connect; that one recovers its own outage alone", async () => {
    let recovered = 0;
    let reads = 0;
    let drop = true;
    const s = await setup({
      whenLost: "not-run",
      backoffMs: [0],
      onRecovered: () => recovered++,
      outageBefore: () => {
        reads++;
        return false;
      },
      remoteRun: async (_, _hang, _options, kill) => {
        if (!drop) return { ...REPORT, completedFiles: [REF] };
        kill();
        return new Promise(() => {});
      },
    });
    await s.lane.run([REF], background());
    expect(recovered).toBe(0);
    drop = false;
    await s.lane.run([REF], background());
    await until(() => recovered === 1);
    expect(reads).toBe(1);
  });
});
