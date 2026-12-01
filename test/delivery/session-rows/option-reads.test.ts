import { describe, expect, it } from "vitest";
import { createDelivery, type DeliveryOptions } from "../../../src/core/delivery/delivery.js";
import { createStateSink } from "../../../src/core/state/sink.js";
import type { AbsolutePath } from "../../../src/core/types/common.js";
import type { Consumer, RegisterOptions } from "../../../src/core/types/delivery.js";
import type { Store } from "../../../src/core/types/store.js";
import type { HarnessProcess } from "../../../src/core/types/store-records.js";
import { check, freshStore, result, setKey, WT } from "../../state/helpers.js";
import { fixedStatus } from "../fakes.js";
import { liveDaemonAt, traced } from "../trace-store.js";

/*
 * Review 0.1.715 (rows 005-136 and 005-137): the walks read each injected option at the moment
 * the hand-written lists read it, and call `harnessProcess` on the options object. The store
 * traces do not see an option read, so these cases count them through getters.
 */

const C1: Consumer = { worktreeId: WT, sessionId: "s1", agentId: "main" };
const T0 = 10_000;
const NONE = { checkpointId: null };
const A = check("a");
const PROCESS: HarnessProcess = { pid: 7, startTime: 9, pidNamespace: "pid:[1]" };

function listed(): { readonly raw: Store; readonly fail: () => void } {
  const raw = freshStore();
  liveDaemonAt(raw, WT, T0);
  setKey(raw, "k1");
  const sink = createStateSink(raw, { now: () => 1 });
  sink.applyResults(WT, 0, [result(A, "pass", { revision: 0 })], NONE);
  return { raw, fail: () => sink.applyResults(WT, 0, [result(A, "fail", { revision: 0 })], NONE) };
}

describe("a registration reads each option where the hand-written list read it", () => {
  it("reads the four registration options once, before the transaction", async () => {
    const { raw } = listed();
    const { store, trace } = traced(raw);
    const read = (name: string) => trace.push(`get ${name}`);
    const asked: RegisterOptions = {
      get inTurn() {
        read("inTurn");
        return true;
      },
      get atStart() {
        read("atStart");
        return true;
      },
      get startingSince() {
        read("startingSince");
        return T0;
      },
      get owesText() {
        read("owesText");
        return { primer: true };
      },
    };

    await createDelivery(store, { status: fixedStatus(), now: () => T0 }).register(C1, asked);

    expect(trace.slice(0, 5)).toEqual([
      "get inTurn",
      "get atStart",
      "get startingSince",
      "get owesText",
      "begin",
    ]);
    expect(trace.filter((line) => line.startsWith("get "))).toHaveLength(4);
  });

  it("calls harnessProcess on the options object, then reads the version once", async () => {
    const { raw } = listed();
    const { store, trace } = traced(raw);
    const options: DeliveryOptions & { readonly process: HarnessProcess } = {
      status: fixedStatus(),
      now: () => T0,
      process: PROCESS,
      harnessProcess(this: { readonly process: HarnessProcess }) {
        trace.push("call harnessProcess");
        return this.process;
      },
      get squealVersion() {
        trace.push("get squealVersion");
        return "9.9.9";
      },
    };

    await createDelivery(store, options).register(C1, { atStart: true, inTurn: true });

    const closing = trace.filter(
      (line) =>
        line === "call harnessProcess" ||
        line === "get squealVersion" ||
        line === "meta.set harnessProcess" ||
        line === "meta.set consumerVersion" ||
        line === "meta.set turn",
    );
    expect(closing).toEqual([
      "meta.set turn",
      "call harnessProcess",
      "meta.set harnessProcess",
      "get squealVersion",
      "meta.set consumerVersion",
    ]);
    expect(JSON.parse(raw.meta.get(`harness-process:${WT}`) ?? "{}")).toEqual({
      "s1\nmain": PROCESS,
    });
  });
});

describe("a delivery reads commonDir only where it carries liveness or reads the live header", () => {
  function counting(raw: Store) {
    let reads = 0;
    const options: DeliveryOptions = {
      status: fixedStatus(),
      now: () => T0 + 1_000,
      get commonDir(): AbsolutePath {
        reads += 1;
        return "/repo/.git";
      },
    };
    return { delivery: createDelivery(raw, options), reads: () => reads };
  }
  const registered = (raw: Store) =>
    createDelivery(raw, { status: fixedStatus(), now: () => T0 }).register(C1, {
      atStart: true,
      inTurn: true,
    });

  it("a silent peek reads it never, a silent boundary once, a speaking boundary twice", async () => {
    const { raw, fail } = listed();
    await registered(raw);

    const peek = counting(raw);
    expect(await peek.delivery.peek(C1, { kinds: ["pass-to-fail"] })).toBeNull();
    expect(peek.reads()).toBe(0);

    const quiet = counting(raw);
    expect(await quiet.delivery.onToolBoundary(C1)).toBeNull();
    expect(quiet.reads()).toBe(1);

    fail();
    const speaking = counting(raw);
    expect(await speaking.delivery.onToolBoundary(C1)).not.toBeNull();
    expect(speaking.reads()).toBe(2);
  });
});
