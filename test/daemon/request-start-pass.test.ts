import { describe, expect, it, vi } from "vitest";
import type { DaemonRequestSpecs, RunningGate } from "../../src/core/daemon/running.js";
import { bindRequests, running } from "../../src/core/daemon/running.js";

/*
 * Row 025-52 (spec 025 D16): the daemon serves once its feed watches, before
 * the feed's start pass went through the scheduler. A request that plans on
 * the revision (`afterStartPass`) also waits for that pass, so an edit made
 * while the daemon started is in the revision first, as when the daemon
 * served only after it; any other request answers from the watch on.
 */

function deferred() {
  let resolve!: () => void;
  const promise = new Promise<void>((r) => {
    resolve = r;
  });
  return { promise, resolve };
}

interface FakeLoop {
  readonly id: string;
}

/** A gate that serves now, its start pass held until `pass.resolve()`. */
function servingGate() {
  const pass = deferred();
  const gate: RunningGate<FakeLoop> = {
    starting: () => Promise.resolve(),
    startPass: vi.fn(() => pass.promise),
    loop: () => ({ id: "live" }),
  };
  return { gate, pass };
}

/** Whether `promise` settled once the microtasks and one macrotask ran. */
async function settled(promise: Promise<unknown>): Promise<boolean> {
  let done = false;
  void promise.then(
    () => (done = true),
    () => (done = true),
  );
  await new Promise((resolve) => setTimeout(resolve, 0));
  return done;
}

describe("a request and the daemon's start pass (row 025-52)", () => {
  it("afterStartPass waits for the start pass, then calls through", async () => {
    const { gate, pass } = servingGate();
    const call = vi.fn(async (loop: FakeLoop) => loop.id);
    const pending = running(gate, { stopped: { refuse: true }, afterStartPass: true }, call)();
    expect(await settled(pending)).toBe(false);
    expect(call).not.toHaveBeenCalled();
    pass.resolve();
    await expect(pending).resolves.toBe("live");
  });

  it("a request without it answers while the start pass waits", async () => {
    const { gate } = servingGate();
    const call = vi.fn(async (loop: FakeLoop) => loop.id);
    await expect(running(gate, { stopped: { refuse: true } }, call)()).resolves.toBe("live");
    expect(gate.startPass).not.toHaveBeenCalled();
  });

  it("a gate without a start pass serves afterStartPass at starting", async () => {
    const gate: RunningGate<FakeLoop> = {
      starting: () => Promise.resolve(),
      loop: () => ({ id: "live" }),
    };
    const call = async (loop: FakeLoop) => loop.id;
    await expect(
      running(gate, { stopped: { refuse: true }, afterStartPass: true }, call)(),
    ).resolves.toBe("live");
  });

  it("bindRequests passes afterStartPass on: the group run waits, the sync does not", async () => {
    const { gate, pass } = servingGate();
    const named: Record<string, unknown> = {
      requestGroup: {
        stopped: { refuse: true },
        afterStartPass: true,
        call: async () => null,
      },
      requestSync: {
        stopped: { refuse: true },
        call: async () => ({ revision: 3 }),
      },
    };
    // Every other method declares no call, so it is left out.
    const specs = new Proxy(named, {
      get: (target, method: string) => target[method] ?? { call: undefined },
    }) as unknown as DaemonRequestSpecs<FakeLoop>;
    const requests = bindRequests(gate, (fn) => fn, specs);
    const group = requests.requestGroup?.("tests", () => {});
    if (group === undefined) throw new Error("no requestGroup");
    await expect(requests.requestSync?.()).resolves.toEqual({ revision: 3 });
    expect(await settled(group)).toBe(false);
    pass.resolve();
    await expect(group).resolves.toBeNull();
  });
});
