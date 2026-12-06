import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createRecoveringRunner } from "../../src/core/daemon/runner.js";
import type { InvalidatedPath, RunnerAdapter } from "../../src/core/types/runner.js";
import { NO_TRAITS } from "../../src/core/types/runner-traits.js";
import { CONFIG, edit, fakes, gate, IDLE, idleRunner } from "./quiet-invalidate-fixture.js";

/*
 * Spec 026 D8.3, "A runner host here that only ran" (row 026-109): a
 * recovering runner's `invalidateIfLive` is an invalidation that neither
 * holds the adapter up nor starts one. A live adapter hears the paths with
 * the idle clock held but not restarted (021 D20.2), as for a recheck. A
 * closed one stays closed, and the paths it missed are kept for the first
 * report after the next call starts an adapter (021 D20.3: a config file
 * changed while closed still recreates its project). A gone or failed
 * adapter is not started by it; the next call retries a failed one. `invalidate` is unchanged.
 */

const ref = { project: "unit", path: "a.test.ts" };
const config: InvalidatedPath[] = [{ path: CONFIG, kind: "change" }];
const run = (adapter: RunnerAdapter) =>
  adapter.run([ref], { runId: "r", logDir: "/tmp/l", timeoutMs: null });

beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
});

describe("invalidateIfLive on a live adapter (026 D8.3, 021 D20.2)", () => {
  it("hears the paths and does not restart the idle time", async () => {
    const f = fakes();
    const adapter = idleRunner(f);
    await run(adapter);
    vi.advanceTimersByTime(IDLE - 1);
    expect(await adapter.invalidateIfLive(edit)).toEqual({ recreatedProjects: [] });
    expect(f.heard).toEqual(["1: src/a.ts"]);
    vi.advanceTimersByTime(1);
    expect(f.closed).toEqual([1]);
  });

  it("reports what the adapter recreates for the paths", async () => {
    const f = fakes();
    const adapter = idleRunner(f);
    await run(adapter);
    expect(await adapter.invalidateIfLive(config)).toEqual({ recreatedProjects: ["unit"] });
  });

  it("leaves invalidate counting: it restarts the time", async () => {
    const f = fakes();
    const adapter = idleRunner(f);
    await run(adapter);
    vi.advanceTimersByTime(IDLE - 1);
    await adapter.invalidate(edit);
    vi.advanceTimersByTime(IDLE - 1);
    expect(f.closed).toEqual([]);
  });
});

describe("invalidateIfLive after a planned close (026 D8.3, 021 D20.3)", () => {
  it("starts no adapter, and the first report after the next call started one has the paths it missed", async () => {
    const f = fakes();
    const adapter = idleRunner(f);
    await adapter.environment();
    vi.advanceTimersByTime(IDLE);
    expect(f.closed).toEqual([1]);
    f.config.unit = '{"changed":true}';
    expect(await adapter.invalidateIfLive(config)).toEqual({ recreatedProjects: [] });
    expect(await adapter.invalidateIfLive(edit)).toEqual({ recreatedProjects: [] });
    expect(f.made).toEqual([1]);
    expect(f.heard).toEqual([]);
    await run(adapter);
    expect(f.made).toEqual([1, 2]);
    expect(await adapter.invalidateIfLive(edit)).toEqual({ recreatedProjects: ["unit"] });
    expect(f.heard).toEqual([`2: ${CONFIG},src/a.ts`]);
    expect(await adapter.invalidateIfLive(edit)).toEqual({ recreatedProjects: [] });
  });

  it("reports a project whose environment moved while closed", async () => {
    const f = fakes();
    const adapter = idleRunner(f);
    await adapter.environment();
    vi.advanceTimersByTime(IDLE);
    f.config.e2e = '{"python":"3.13"}';
    await adapter.invalidateIfLive(edit);
    await run(adapter);
    expect(await adapter.invalidateIfLive(edit)).toEqual({ recreatedProjects: ["e2e"] });
  });

  it("keeps the missed paths for an invalidate that reopens, and across another close with no batch", async () => {
    const f = fakes();
    const adapter = idleRunner(f);
    await run(adapter);
    vi.advanceTimersByTime(IDLE);
    await adapter.invalidateIfLive(config);
    await run(adapter);
    vi.advanceTimersByTime(IDLE);
    expect(f.closed).toEqual([1, 2]);
    expect(await adapter.invalidate(edit)).toEqual({ recreatedProjects: ["unit"] });
    expect(f.made).toEqual([1, 2, 3]);
    expect(f.heard).toEqual([`3: ${CONFIG},src/a.ts`]);
  });

  it("names a path once, as it last changed", async () => {
    const f = fakes();
    const adapter = idleRunner(f);
    await run(adapter);
    vi.advanceTimersByTime(IDLE);
    await adapter.invalidateIfLive([{ path: "src/b.ts", kind: "add" }]);
    await adapter.invalidateIfLive(edit);
    await adapter.invalidateIfLive([{ path: "src/b.ts", kind: "change" }]);
    await run(adapter);
    await adapter.invalidateIfLive(edit);
    expect(f.heard).toEqual(["2: src/b.ts,src/a.ts"]);
  });
});

describe("invalidateIfLive and a failed or gone adapter (021 D7)", () => {
  it("does not retry a failed creation", async () => {
    let attempts = 0;
    const adapter = createRecoveringRunner({
      name: "vitest",
      adapterVersion: "1",
      traits: NO_TRAITS,
      create: async () => {
        attempts++;
        throw new Error("broken config");
      },
      onFailure: () => {},
      idleMs: () => IDLE,
    });
    expect(await adapter.open()).toBe(false);
    expect(await adapter.invalidateIfLive(config)).toEqual({ recreatedProjects: [] });
    expect(attempts).toBe(1);
  });

  it("lets the next call retry a failed creation, as an invalidate's batch would", async () => {
    let attempts = 0;
    const f = fakes();
    const adapter = createRecoveringRunner({
      name: "vitest",
      adapterVersion: "1",
      traits: NO_TRAITS,
      create: async () => {
        attempts++;
        if (attempts === 1) throw new Error("broken config");
        return f.create();
      },
      onFailure: () => {},
      idleMs: () => IDLE,
    });
    expect(await adapter.open()).toBe(false);
    await expect(run(adapter)).rejects.toThrow("broken config");
    expect(attempts).toBe(1);
    await adapter.invalidateIfLive(config);
    expect(attempts).toBe(1);
    expect((await run(adapter)).end).toBe("completed");
    expect(attempts).toBe(2);
  });

  it("does not replace a gone adapter; after a call replaced it, every project is recreated", async () => {
    const f = fakes();
    let dead: RunnerAdapter | null = null;
    const adapter = createRecoveringRunner({
      name: "vitest",
      adapterVersion: "1",
      traits: NO_TRAITS,
      create: f.create,
      onFailure: () => {},
      gone: (a) => a === dead,
      idleMs: () => IDLE,
    });
    await run(adapter);
    dead = f.adapters[0] ?? null;
    expect(await adapter.invalidateIfLive(edit)).toEqual({ recreatedProjects: [] });
    expect(f.made).toEqual([1]);
    await run(adapter);
    expect(f.made).toEqual([1, 2]);
    expect(await adapter.invalidateIfLive(edit)).toEqual({ recreatedProjects: ["e2e", "unit"] });
    expect(await adapter.invalidateIfLive(edit)).toEqual({ recreatedProjects: [] });
  });
});

describe("invalidateIfLive meanwhile (026 D8.3)", () => {
  it("closes after an invalidation in flight when the idle time ran out", async () => {
    const f = fakes();
    const held = gate();
    let hold = false;
    const adapter = createRecoveringRunner({
      name: "vitest",
      adapterVersion: "1",
      traits: NO_TRAITS,
      create: async () => {
        const made = await f.create();
        return {
          ...made,
          invalidate: async (paths) => {
            if (hold) await held.wait;
            return made.invalidate(paths);
          },
        };
      },
      onFailure: () => {},
      idleMs: () => IDLE,
    });
    await run(adapter);
    vi.advanceTimersByTime(IDLE - 1);
    hold = true;
    const heard = adapter.invalidateIfLive(edit);
    await vi.advanceTimersByTimeAsync(10);
    expect(f.closed).toEqual([]);
    held.release();
    await heard;
    expect(f.closed).toEqual([1]);
  });

  it("gives a run that starts while it is in flight against a closed runner one adapter", async () => {
    const f = fakes();
    const adapter = idleRunner(f);
    await run(adapter);
    vi.advanceTimersByTime(IDLE);
    const both = [adapter.invalidateIfLive(config), run(adapter)];
    await Promise.all(both);
    expect(f.made).toEqual([1, 2]);
    expect(await adapter.invalidateIfLive(edit)).toEqual({ recreatedProjects: ["unit"] });
  });

  it("waits for a creation a run started, and that adapter hears the paths", async () => {
    const f = fakes();
    const adapter = idleRunner(f);
    await run(adapter);
    vi.advanceTimersByTime(IDLE);
    const creation = f.holdNext();
    const running = run(adapter);
    await vi.advanceTimersByTimeAsync(0);
    const heard = adapter.invalidateIfLive(config);
    creation.release();
    expect(await heard).toEqual({ recreatedProjects: ["unit"] });
    await running;
    expect(f.made).toEqual([1, 2]);
    expect(f.heard).toEqual([`2: ${CONFIG}`]);
  });
});
