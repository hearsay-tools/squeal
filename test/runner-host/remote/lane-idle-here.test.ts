import { afterEach, describe, expect, it, vi } from "vitest";
import type { InvalidatedPath } from "../../../src/core/types/runner.js";
import { CONFIG, edit, fakes, IDLE, idleRunner } from "../../daemon/quiet-invalidate-fixture.js";
import { background, REF, setup } from "./lane-fixture.js";

/*
 * Spec 026 D8.3, "A runner host here that only ran" (row 026-109): under
 * `planning: "remote"`, a runner host here started for a run here (here a
 * `remote.alwaysLocal` file) hears each edit's paths while it is up, but an
 * edit neither holds it up nor starts it. It closes `runner.hostIdleMinutes`
 * after its last run or planning call here, however often the worktree is
 * edited; the next run here starts a new host, and the first invalidation
 * after reports a config file changed while it was closed (021 D20.3).
 * While planning falls back here (`whenLost: "local"`), edits count as
 * before: an edit reopens a closed host and reports drift in the batch.
 *
 * 0.1.759: three daemons kept such a host 13 to 22 minutes past an 8 minute
 * limit after one `alwaysLocal` run each.
 */

const REMOTE = {
  planning: "remote" as const,
  lanes: ["edit", "background"] as const,
  alwaysLocal: [REF.path],
};
const MISSING = "tests need python3; not found on PATH there";
const MINUTE = 60_000;
const config: InvalidatedPath[] = [{ path: CONFIG, kind: "change" }];

/** The idle clock's timers are fake from here; the lane's connect is over. */
const fakeClock = () => vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });

afterEach(() => {
  vi.useRealTimers();
});

describe("a runner host here that only ran, under remote planning (026 D8.3, row 026-109)", () => {
  it("closes at the idle limit while an edit comes every minute", async () => {
    const f = fakes();
    const s = await setup({ ...REMOTE, here: () => idleRunner(f) });
    fakeClock();
    await s.lane.run([REF], background());
    expect(f.made).toEqual([1]);
    expect(s.remoteRuns).toEqual([]);
    for (let minute = 1; minute <= 20; minute++) {
      await vi.advanceTimersByTimeAsync(MINUTE);
      if (minute === IDLE / MINUTE - 1) expect(f.closed).toEqual([]);
      await s.lane.invalidate(edit);
    }
    expect(f.closed).toEqual([1]);
    expect(f.made).toEqual([1]);
    // It heard each edit while it was up: the seven before the limit.
    expect(f.heard).toEqual(Array.from({ length: 7 }, () => "1: src/a.ts"));
  });

  it("starts no host at an edit after the close; the next run here does, and the first edit after reports the config changed meanwhile", async () => {
    const f = fakes();
    const s = await setup({ ...REMOTE, here: () => idleRunner(f) });
    // The remote host lists once, as at a start: until then its invalidations ask for a listing (row 011-493).
    await s.lane.testFiles();
    fakeClock();
    await s.lane.run([REF], background());
    await vi.advanceTimersByTimeAsync(IDLE);
    expect(f.closed).toEqual([1]);
    f.config.unit = '{"changed":true}';
    expect(await s.lane.invalidate(config)).toEqual({ recreatedProjects: [] });
    for (let i = 0; i < 3; i++) await s.lane.invalidate(edit);
    expect(f.made).toEqual([1]);
    await s.lane.run([REF], background());
    expect(f.made).toEqual([1, 2]);
    expect(await s.lane.invalidate(edit)).toEqual({ recreatedProjects: ["unit"] });
    expect(f.heard.at(-1)).toBe(`2: ${CONFIG},src/a.ts`);
    // Reported once: the next batch is the new host's own.
    expect(await s.lane.invalidate(edit)).toEqual({ recreatedProjects: [] });
    // That host closes when idle too.
    await vi.advanceTimersByTimeAsync(IDLE);
    expect(f.closed).toEqual([1, 2]);
  });

  it("is quiet again once planning reached the remote after a fallback here", async () => {
    const f = fakes();
    let down = true;
    const s = await setup({ ...REMOTE, unreachable: () => down, here: () => idleRunner(f) });
    await s.lane.affected(["src/a.ts"]);
    down = false;
    s.advance(MINUTE);
    await s.lane.affected(["src/a.ts"]);
    expect(s.remoteCalls).toContain("affected src/a.ts");
    fakeClock();
    await s.lane.run([REF], background());
    // Asleep, the remote is not ready; planning no longer falls back here all the same.
    expect(await s.lane.sleep(async () => {})).toBe("slept");
    for (let minute = 1; minute <= 10; minute++) {
      await vi.advanceTimersByTimeAsync(MINUTE);
      await s.lane.invalidate(edit);
    }
    expect(f.closed).toEqual([1]);
    expect(f.made).toEqual([1]);
  });
});

describe("planning here while the remote is down (026 D8.3, 021 D20.3)", () => {
  it("reopens a closed host at an edit under whenLost local and reports drift in that batch", async () => {
    const f = fakes();
    const here = idleRunner(f);
    const s = await setup({ ...REMOTE, refusal: MISSING, here: () => here });
    fakeClock();
    await s.lane.affected(["src/a.ts"]);
    await s.lane.run([REF], background());
    // The environment the scheduler keyed, as planning here asks it.
    await here.environment();
    await vi.advanceTimersByTimeAsync(IDLE);
    expect(f.closed).toEqual([1]);
    f.config.e2e = '{"python":"3.13"}';
    expect(await s.lane.invalidate(config)).toEqual({ recreatedProjects: ["e2e", "unit"] });
    expect(f.made).toEqual([1, 2]);
    // An edit holds it up: the limit counts from the last one.
    await vi.advanceTimersByTimeAsync(IDLE - MINUTE);
    await s.lane.invalidate(edit);
    await vi.advanceTimersByTimeAsync(IDLE - MINUTE);
    expect(f.closed).toEqual([1]);
  });
});
