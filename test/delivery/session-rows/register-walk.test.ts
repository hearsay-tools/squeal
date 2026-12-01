import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { createDelivery, type DeliveryOptions } from "../../../src/core/delivery/delivery.js";
import type { Consumer } from "../../../src/core/types/delivery.js";
import { freshStore, WT } from "../../state/helpers.js";
import { fixedStatus } from "../fakes.js";
import { liveDaemonAt, metaRows, traced, tracedClock } from "../trace-store.js";

const C1: Consumer = { worktreeId: WT, sessionId: "s1", agentId: "main" };
const SLOT = "s1\nmain";
const T0 = 10_000;
const HEAD_SHA = "a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2";
const HARNESS = { pid: 101, startTime: 10, pidNamespace: "pid:[1]" };

const tempDirs: string[] = [];

function fakeGitRoot(head: string): string {
  const dir = mkdtempSync(join(tmpdir(), "squeal-register-walk-"));
  tempDirs.push(dir);
  mkdirSync(join(dir, ".git"), { recursive: true });
  writeFileSync(join(dir, ".git", "HEAD"), `${head}\n`, "utf8");
  return dir;
}

afterEach(() => {
  for (const dir of tempDirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});

describe("register trace: injected readers (row 005-136)", () => {
  it("calls harnessProcess after turn and before consumerVersion, and reads root HEAD once for a fresh session", async () => {
    const root = fakeGitRoot(HEAD_SHA);
    const raw = freshStore();
    liveDaemonAt(raw, WT, T0);
    const { store, trace, watchClock } = traced(raw);
    const options: DeliveryOptions = {
      status: fixedStatus(),
      now: tracedClock(T0, trace),
      harnessProcess: () => {
        trace.push("options.harnessProcess");
        return HARNESS;
      },
      squealVersion: "0.1.709",
      get root() {
        trace.push("options.root");
        return root;
      },
    };
    const delivery = createDelivery(store, options);

    const stop = watchClock();
    try {
      await delivery.register(C1, { atStart: true, inTurn: true });
    } finally {
      stop();
    }

    const holdToldIdx = trace.indexOf("meta.get holdTold");
    const rootIdx = trace.indexOf("options.root");
    const registeredLeftIdx = trace.indexOf("meta.get registeredLeft");
    const turnSetIdx = trace.indexOf("meta.set turn");
    const harnessReadIdx = trace.indexOf("options.harnessProcess");
    const harnessSetIdx = trace.indexOf("meta.set harnessProcess");
    const versionSetIdx = trace.indexOf("meta.set consumerVersion");

    expect(trace.filter((entry) => entry === "options.root")).toHaveLength(1);
    expect(rootIdx).toBeGreaterThan(holdToldIdx);
    expect(rootIdx).toBeLessThan(registeredLeftIdx);

    expect(trace.filter((entry) => entry === "options.harnessProcess")).toHaveLength(1);
    expect(harnessReadIdx).toBeGreaterThan(turnSetIdx);
    expect(harnessReadIdx).toBeLessThan(harnessSetIdx);
    expect(harnessSetIdx).toBeLessThan(versionSetIdx);

    const rows = metaRows(raw, WT);
    expect(rows.registered).toEqual({
      [SLOT]: { since: 0, gaps: [], scanned: 1, head: HEAD_SHA },
    });
    expect(rows.harnessProcess).toEqual({ [SLOT]: HARNESS });
    expect(rows.consumerVersion).toEqual({ [SLOT]: "0.1.709" });
  });

  it("does not read root HEAD for a still-registered consumer, and still calls harnessProcess between turn and consumerVersion", async () => {
    const root = fakeGitRoot(HEAD_SHA);
    const raw = freshStore();
    liveDaemonAt(raw, WT, T0);
    await createDelivery(raw, { status: fixedStatus(), now: () => T0, root }).register(C1, {
      atStart: true,
    });

    const { store, trace, watchClock } = traced(raw);
    const options: DeliveryOptions = {
      status: fixedStatus(),
      now: tracedClock(T0 + 1_000, trace),
      harnessProcess: () => {
        trace.push("options.harnessProcess");
        return HARNESS;
      },
      squealVersion: "0.1.709",
      get root() {
        trace.push("options.root");
        return root;
      },
    };
    const delivery = createDelivery(store, options);

    const stop = watchClock();
    try {
      await delivery.register(C1, { inTurn: true });
    } finally {
      stop();
    }

    expect(trace.filter((entry) => entry === "options.root")).toHaveLength(0);

    const turnSetIdx = trace.indexOf("meta.set turn");
    const harnessReadIdx = trace.indexOf("options.harnessProcess");
    const harnessSetIdx = trace.indexOf("meta.set harnessProcess");
    const versionSetIdx = trace.indexOf("meta.set consumerVersion");

    expect(trace.filter((entry) => entry === "options.harnessProcess")).toHaveLength(1);
    expect(harnessReadIdx).toBeGreaterThan(turnSetIdx);
    expect(harnessReadIdx).toBeLessThan(harnessSetIdx);
    expect(harnessSetIdx).toBeLessThan(versionSetIdx);
  });
});
