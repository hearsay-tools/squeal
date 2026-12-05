import { describe, expect, it } from "vitest";
import { REPORT } from "../fake-channel.js";
import { background, REF, setup, until } from "./lane-fixture.js";

/*
 * Row 026-108 S1 (#343): an explicit request (`squeal retry`, `squeal run`,
 * a rerun of `squeal proof`) reaches a lost remote past the lane's backoff
 * (`reachNow`), instead of answering with the outage it last saw until the
 * backoff ends (up to ten minutes). The loss policy stands: under
 * `whenLost: "not-run"` nothing runs here, whether the connect succeeds or
 * fails again. A lane that never connected, or one ready, is left alone.
 */

/** A lane whose first run drops its host; the reconnect then fails while `down` holds. */
async function lost(whenLost: "not-run" | "local") {
  let down = false;
  let drops = 1;
  const s = await setup({
    whenLost,
    unreachable: () => down,
    remoteRun: async (_, _hang, _options, kill) => {
      if (drops-- > 0) {
        down = true;
        kill();
        return new Promise(() => {});
      }
      return { ...REPORT, completedFiles: [REF] };
    },
  });
  const first = await s.lane.run([REF], background());
  return { s, first, up: () => (down = false), stayDown: () => (down = true) };
}

describe("an explicit request past the backoff (row 026-108 S1)", () => {
  it("under not-run, connects again at once and runs there; nothing runs here", async () => {
    const { s, first, up } = await lost("not-run");
    expect(first.notRun).toMatchObject({ kind: "remote-lost" });
    const connects = s.connects.length;
    up();
    // Within the backoff, an ordinary run answers with the outage it saw.
    const cached = await s.lane.run([REF], background());
    expect(cached.notRun).toStrictEqual({ kind: "remote-unreachable", remote: "box" });
    expect(s.connects).toHaveLength(connects);

    s.lane.reachNow();
    const report = await s.lane.run([REF], background());
    expect(report.end).toBe("completed");
    expect(report.completedFiles).toEqual([REF]);
    expect(s.connects).toHaveLength(connects + 1);
    expect(s.lane.report()).toMatchObject({ state: "ready" });
    expect(s.localRuns).toHaveLength(0);
  });

  it("under not-run, a connect that fails again leaves the files not run, none here", async () => {
    const { s, stayDown } = await lost("not-run");
    stayDown();
    const connects = s.connects.length;
    s.lane.reachNow();
    const report = await s.lane.run([REF], background());
    expect(s.connects).toHaveLength(connects + 1);
    expect(report.completedFiles).toEqual([]);
    expect(report.notRun).toStrictEqual({ kind: "remote-unreachable", remote: "box" });
    expect(s.lane.report()).toMatchObject({ state: "unreachable", reason: "the host ended" });
    expect(s.localRuns).toHaveLength(0);
  });

  it("under local, connects again at once, and the next run goes there", async () => {
    const { s, first, up } = await lost("local");
    expect(first.end).toBe("completed");
    expect(s.localRuns).toHaveLength(1);
    up();
    const connects = s.connects.length;
    await s.lane.run([REF], background());
    expect(s.localRuns).toHaveLength(2);
    expect(s.connects).toHaveLength(connects);

    s.lane.reachNow();
    await until(() => s.lane.report().state === "ready");
    const remoteRuns = s.remoteRuns.length;
    const report = await s.lane.run([REF], background());
    expect(report.completedFiles).toEqual([REF]);
    expect(s.remoteRuns).toHaveLength(remoteRuns + 1);
    expect(s.localRuns).toHaveLength(2);
  });

  it("leaves a lane that never connected, and a ready one, as they are", async () => {
    const lazy = await setup({ whenLost: "not-run", eager: false });
    lazy.lane.reachNow();
    expect(lazy.connects).toHaveLength(0);
    expect(lazy.lane.report()).toMatchObject({ state: "not connected" });

    const ready = await setup({ whenLost: "not-run" });
    ready.lane.reachNow();
    expect(ready.connects).toHaveLength(1);
    expect(ready.lane.report()).toMatchObject({ state: "ready" });
  });
});
