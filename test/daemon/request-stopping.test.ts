import { describe, expect, it, vi } from "vitest";
import type { DaemonRequestSpecs, RunningGate } from "../../src/core/daemon/running.js";
import { bindRequests, NOT_RUNNING, running } from "../../src/core/daemon/running.js";
import type { RelativePath } from "../../src/core/types/common.js";
import type { FullSuiteCheckpoint, FullSuiteRequest } from "../../src/core/types/scheduler.js";

function deferred<T = void>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((r) => {
    resolve = r;
  });
  return { promise, resolve };
}

interface FakeLoop {
  readonly id: string;
}

describe("running() stopping guard", () => {
  it("refuse awaits starting and rejects with NOT_RUNNING when no loop is running", async () => {
    const start = deferred();
    const current: FakeLoop | null = null;
    const gate: RunningGate<FakeLoop> = {
      starting: vi.fn(() => start.promise),
      loop: () => current,
    };
    const call = vi.fn(async (loop: FakeLoop, arg: string) => `${loop.id}:${arg}`);
    const guarded = running(gate, { stopped: { refuse: true } }, call);

    const pending = guarded("alpha");
    expect(gate.starting).toHaveBeenCalledTimes(1);
    expect(call).not.toHaveBeenCalled();

    start.resolve();
    await expect(pending).rejects.toThrow(NOT_RUNNING);
    expect(call).not.toHaveBeenCalled();
  });

  it("refuse sees a loop that becomes ready during starting and forwards arguments", async () => {
    const start = deferred();
    let current: FakeLoop | null = null;
    const gate: RunningGate<FakeLoop> = {
      starting: vi.fn(() => start.promise),
      loop: () => current,
    };
    const call = vi.fn(async (loop: FakeLoop, a: string, b: number) => `${loop.id}:${a}:${b}`);
    const guarded = running(gate, { stopped: { refuse: true } }, call);

    const pending = guarded("beta", 7);
    current = { id: "live" };
    start.resolve();

    await expect(pending).resolves.toBe("live:beta:7");
    expect(call).toHaveBeenCalledWith({ id: "live" }, "beta", 7);
  });

  it("refuse rejects if the daemon stops while starting is still pending", async () => {
    const start = deferred();
    let current: FakeLoop | null = { id: "live" };
    const gate: RunningGate<FakeLoop> = {
      starting: () => start.promise,
      loop: () => current,
    };
    const call = vi.fn(async (loop: FakeLoop) => loop.id);
    const guarded = running(gate, { stopped: { refuse: true } }, call);

    const pending = guarded();
    current = null;
    start.resolve();

    await expect(pending).rejects.toThrow(NOT_RUNNING);
    expect(call).not.toHaveBeenCalled();
  });

  it("skip awaits starting, resolves undefined when stopped, and calls through when live", async () => {
    const start = deferred();
    let current: FakeLoop | null = null;
    const gate: RunningGate<FakeLoop> = {
      starting: vi.fn(() => start.promise),
      loop: () => current,
    };
    const call = vi.fn(async (_loop: FakeLoop, tag: string) => {
      void tag;
    });
    const guarded = running(gate, { stopped: { skip: true } }, call);

    const stopped = guarded("ignored");
    start.resolve();
    await expect(stopped).resolves.toBeUndefined();
    expect(call).not.toHaveBeenCalled();

    current = { id: "live" };
    await expect(guarded("ran")).resolves.toBeUndefined();
    expect(call).toHaveBeenCalledWith({ id: "live" }, "ran");
  });

  it("answer returns a sync or async fallback when stopped and calls through when live", async () => {
    let current: FakeLoop | null = null;
    const gate: RunningGate<FakeLoop> = {
      starting: async () => {},
      loop: () => current,
    };
    const syncAnswer = vi.fn(() => true);
    const callSync = vi.fn(async (_loop: FakeLoop) => false);
    const syncGuarded = running(gate, { stopped: { answer: syncAnswer } }, callSync);

    await expect(syncGuarded()).resolves.toBe(true);
    expect(syncAnswer).toHaveBeenCalledTimes(1);
    expect(callSync).not.toHaveBeenCalled();

    const asyncAnswer = vi.fn(async () => "from-store");
    const callAsync = vi.fn(async (loop: FakeLoop) => loop.id);
    const asyncGuarded = running(gate, { stopped: { answer: asyncAnswer } }, callAsync);

    await expect(asyncGuarded()).resolves.toBe("from-store");
    expect(asyncAnswer).toHaveBeenCalledTimes(1);

    current = { id: "live" };
    await expect(syncGuarded()).resolves.toBe(false);
    await expect(asyncGuarded()).resolves.toBe("live");
    expect(syncAnswer).toHaveBeenCalledTimes(1);
    expect(asyncAnswer).toHaveBeenCalledTimes(1);
  });

  it("awaitStart: false skips gate.starting() both when stopped and when live", async () => {
    const never = new Promise<void>(() => {});
    let current: FakeLoop | null = null;
    const starting = vi.fn(() => never);
    const gate: RunningGate<FakeLoop> = {
      starting,
      loop: () => current,
    };
    const call = vi.fn(async (loop: FakeLoop) => loop.id === "held");
    const guarded = running(gate, { stopped: { answer: () => true }, awaitStart: false }, call);

    await expect(guarded()).resolves.toBe(true);
    expect(starting).not.toHaveBeenCalled();
    expect(call).not.toHaveBeenCalled();

    current = { id: "live" };
    await expect(guarded()).resolves.toBe(false);
    expect(starting).not.toHaveBeenCalled();
    expect(call).toHaveBeenCalledWith({ id: "live" });
  });
});

describe("bindRequests() and DaemonRequestSpecs type rules", () => {
  it("applies watch, before, stopping rules, ungated calls, and omits absent optional tells", async () => {
    const start = deferred();
    let current: FakeLoop | null = null;
    const gate: RunningGate<FakeLoop> = {
      starting: () => start.promise,
      loop: () => current,
    };
    const order: string[] = [];
    const watchedCalls: string[] = [];
    const wrap = <A extends unknown[], T>(call: (...args: A) => T) => {
      return (...args: A): T => {
        watchedCalls.push("wrapped");
        return call(...args);
      };
    };

    const specs = {
      onActivity: { call: () => order.push("activity") },
      onNudge: { call: () => order.push("nudge") },
      onStop: { call: () => order.push("stop") },
      onStepDown: { call: (v) => order.push(`step-down:${v}`) },
      commitAsk: { ungated: "commit daemon only", call: undefined },
      requestRetries: { stopped: { skip: true }, call: async () => void order.push("retries") },
      requestPromotion: { stopped: { skip: true }, call: async () => void order.push("promote") },
      requestFocus: { stopped: { skip: true }, call: async () => void order.push("focus") },
      requestHold: {
        stopped: { answer: () => false },
        awaitStart: false,
        watch: true,
        call: async () => true,
      },
      requestResume: {
        stopped: { answer: () => {} },
        awaitStart: false,
        watch: true,
        call: async () => {},
      },
      requestFullSuite: {
        stopped: { refuse: true },
        watch: true,
        call: async (_loop, _req: FullSuiteRequest): Promise<FullSuiteCheckpoint> => {
          throw new Error("not used");
        },
      },
      requestSlowSuite: {
        stopped: { refuse: true },
        watch: true,
        call: async () => ({ revision: 1, queued: 0 }),
      },
      requestGroup: {
        stopped: { refuse: true },
        watch: true,
        before: (_group, held) => {
          order.push("before-group");
          held({ kind: "startup", since: 0 });
        },
        call: async () => null,
      },
      requestSync: {
        stopped: { refuse: true },
        watch: true,
        call: async () => ({ revision: 1 }),
      },
      requestRemoteSleep: {
        ungated: "direct remote lane",
        call: async () => ({ kind: "none" as const, reason: "no remote" }),
      },
      requestExecBegin: {
        ungated: "direct remote lane",
        call: async () => ({ placement: "local" as const, reason: "no remote" }),
      },
      requestExecEnd: {
        ungated: "direct remote lane",
        call: async () => ({ kind: "none" as const, reason: "no remote" }),
      },
      requestWrite: {
        ungated: "own stopping predicate",
        watch: true,
        call: async () => {
          order.push("write");
        },
      },
      requestImport: {
        ungated: "own stopping predicate",
        watch: true,
        call: async () => ({ busyMs: 0 }),
      },
      requestKeep: {
        ungated: "code store write",
        call: async () => ({ kept: true }),
      },
    } satisfies DaemonRequestSpecs<FakeLoop>;

    const port = bindRequests(gate, wrap, specs);

    expect("commitAsk" in port).toBe(false);

    // Ungated request runs without awaiting starting or a live loop.
    await expect(port.requestRemoteSleep?.()).resolves.toEqual({
      kind: "none",
      reason: "no remote",
    });
    // requestKeep is not watched, requestWrite is watched.
    await port.requestKeep?.({ path: "a.ts" as RelativePath, content: "" } as never);
    expect(watchedCalls).toHaveLength(0);
    await port.requestWrite?.({} as never);
    expect(watchedCalls).toHaveLength(1);

    // requestGroup runs `before` before awaiting starting, then refuses when stopped.
    const heldEvents: unknown[] = [];
    const groupPromise = port.requestGroup?.("slow", (event) => heldEvents.push(event));
    expect(order).toContain("before-group");
    expect(heldEvents).toEqual([{ kind: "startup", since: 0 }]);
    start.resolve();
    await expect(groupPromise).rejects.toThrow(NOT_RUNNING);

    // Hold answers from fallback without awaiting starting; when live, calls through.
    await expect(port.requestHold?.()).resolves.toBe(false);
    current = { id: "live" };
    await expect(port.requestHold?.()).resolves.toBe(true);
    await expect(port.requestSync()).resolves.toEqual({ revision: 1 });
  });

  it("rejects an ask or send with no stopping rule, or skip on a non-void ask, at typecheck", () => {
    const gate: RunningGate<FakeLoop> = {
      starting: async () => {},
      loop: () => null,
    };

    // An ask with no stopping rule fails typecheck.
    // @ts-expect-error an ask must declare `stopped` or `ungated`
    const askWithoutRule: DaemonRequestSpecs<FakeLoop>["requestSync"] = {
      call: async () => ({ revision: 1 }),
    };

    // A send with no stopping rule fails typecheck.
    // @ts-expect-error a send must declare `stopped` or `ungated`
    const sendWithoutRule: DaemonRequestSpecs<FakeLoop>["requestRetries"] = {
      call: async () => {},
    };

    // Omitting an ask from the table fails `satisfies DaemonRequestSpecs`.
    // @ts-expect-error missing ask/send members fail DaemonRequestSpecs
    const incomplete = {} satisfies DaemonRequestSpecs<FakeLoop>;

    // `skip` on a non-void running() call fails typecheck.
    const skipNonVoid = running(
      gate,
      // @ts-expect-error skip is only valid when the call returns Promise<void>
      { stopped: { skip: true } },
      async (_loop): Promise<number> => 42,
    );

    expect(askWithoutRule).toBeDefined();
    expect(sendWithoutRule).toBeDefined();
    expect(incomplete).toBeDefined();
    expect(skipNonVoid).toBeTypeOf("function");
  });
});
