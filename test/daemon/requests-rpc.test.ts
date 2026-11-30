import { describe, expect, it } from "vitest";
import {
  type DaemonRequests,
  type DeskLifecycle,
  PORT_METHODS,
} from "../../src/core/daemon/requests-port.js";
import {
  LEGACY_STRING_ERROR,
  type RpcCall,
  type RpcReply,
  rpcClient,
  rpcServer,
} from "../../src/core/daemon/requests-rpc.js";
import type { GroupRequested, Held, HeldBy } from "../../src/core/daemon/run-group.js";
import type {
  EpochMs,
  RelativePath,
  RevisionNumber,
  WorktreeId,
} from "../../src/core/types/common.js";
import type { SyncAnswer } from "../../src/core/types/daemon.js";
import type { ImportRequest, KeepRequest, SentBatch } from "../../src/core/types/daemon-writes.js";

/*
 * Row 011-454 (card 6, wave 2): unit tests for the generic worker/main RPC
 * adapter (`rpcClient`, `rpcServer`).
 */

const WORKTREE = "0123456789abcdef" as WorktreeId;
const BATCH: SentBatch = { sqls: ["INSERT INTO t VALUES (?)"], rows: [[0, "v"]] };
const IMPORT_REQ: ImportRequest = {
  type: "import",
  worktreeId: WORKTREE,
  storeSchema: 7,
  file: "/tmp/export.json",
  fileHash: "a".repeat(64),
  dryRun: false,
};
const KEEP_REQ: KeepRequest = {
  type: "keep",
  id: "keep-1",
  worktreeId: WORKTREE,
  storeSchema: 7,
  write: { kind: "seen", seen: [] },
};

function basePort(overrides: Partial<DaemonRequests> = {}): DaemonRequests {
  return {
    onActivity: () => {},
    requestFullSuite: () => new Promise(() => {}),
    requestSlowSuite: () => new Promise(() => {}),
    requestSync: async () => ({ revision: 1 as RevisionNumber, readers: {} }),
    onStop: () => {},
    onStepDown: () => {},
    ...overrides,
  };
}

function wire(
  portOverrides: Partial<DaemonRequests> = {},
  lifeOverrides: Partial<DeskLifecycle> = {},
) {
  const calls: RpcCall[] = [];
  const replies: RpcReply[] = [];
  const errors: Error[] = [];
  const writeWaits: number[] = [];
  const life: DeskLifecycle = {
    onFailure: () => {},
    onError: (error) => errors.push(error),
    onWriteWait: (waitMs) => writeWaits.push(waitMs),
    ...lifeOverrides,
  };
  let settle: (reply: RpcReply) => void = () => {};
  const handle = rpcServer(basePort(portOverrides), life, (reply) => {
    replies.push(reply);
    settle(reply);
  });
  const client = rpcClient((call) => {
    // Every call posted over worker_threads must survive structuredClone.
    const cloned = structuredClone(call);
    calls.push(cloned);
    handle(cloned);
  });
  settle = client.settle;
  return { port: client.port, settle: client.settle, handle, calls, replies, errors, writeWaits };
}

describe("requests-rpc", () => {
  it("resolves asks and settles concurrent calls out of order through one map", async () => {
    const resolvers: Array<(answer: SyncAnswer) => void> = [];
    const { port, calls, replies } = wire({
      requestSync: () =>
        new Promise<SyncAnswer>((resolve) => {
          resolvers.push(resolve);
        }),
    });

    const first = port.requestSync(["src/a.ts" as RelativePath]);
    const second = port.requestSync(["src/b.ts" as RelativePath], "snapshot");

    expect(calls).toHaveLength(2);
    expect(calls[0]?.id).toBeTypeOf("number");
    expect(calls[1]?.id).toBeTypeOf("number");
    expect(calls[0]?.id).not.toBe(calls[1]?.id);

    const answerB: SyncAnswer = { revision: 2 as RevisionNumber, readers: {} };
    const answerA: SyncAnswer = { revision: 1 as RevisionNumber, readers: {} };
    resolvers[1]?.(answerB);
    resolvers[0]?.(answerA);

    await expect(second).resolves.toEqual(answerB);
    await expect(first).resolves.toEqual(answerA);
    expect(replies).toEqual([
      { type: "reply", id: calls[1]?.id, ok: true, value: answerB },
      { type: "reply", id: calls[0]?.id, ok: true, value: answerA },
    ]);
  });

  it("preserves LEGACY_STRING_ERROR on requestFullSuite and uses error.message on other asks", async () => {
    expect(LEGACY_STRING_ERROR).toEqual(["requestFullSuite"]);
    const { port } = wire({
      requestFullSuite: () => Promise.reject(new Error("the daemon is not running a scheduler")),
      requestSlowSuite: () => Promise.reject(new Error("the daemon is not running a scheduler")),
      requestSync: () => Promise.reject("plain rejection"),
    });

    await expect(port.requestFullSuite({ force: false })).rejects.toThrow(
      "Error: the daemon is not running a scheduler",
    );
    await expect(port.requestSlowSuite()).rejects.toThrow("the daemon is not running a scheduler");
    await expect(port.requestSync()).rejects.toThrow("plain rejection");
  });

  it("delivers progress slots while pending and drops progress after reply", async () => {
    const state: {
      reportHeld: Held | null;
      resolveGroup: ((value: GroupRequested | null) => void) | null;
    } = { reportHeld: null, resolveGroup: null };
    const { port, settle, calls, replies } = wire({
      requestGroup: (_group, held, paths, options) => {
        expect(paths).toEqual(["src/a.ts"]);
        expect(options).toEqual({ lead: true });
        state.reportHeld = held;
        return new Promise((resolve) => {
          state.resolveGroup = resolve;
        });
      },
    });

    const heard: HeldBy[] = [];
    const pending = port.requestGroup(
      "slow",
      (holder) => heard.push(holder),
      ["src/a.ts" as RelativePath],
      { lead: true },
    );

    expect(calls).toHaveLength(1);
    const callId = calls[0]?.id;
    expect(typeof callId).toBe("number");
    expect(typeof calls[0]?.args[1]).not.toBe("function");

    const firstHolder: HeldBy = { kind: "scheduler", operation: "keying", since: 10 as EpochMs };
    const secondHolder: HeldBy = { kind: "listing", revision: 4 };
    state.reportHeld?.(firstHolder);
    state.reportHeld?.(secondHolder);
    expect(heard).toEqual([firstHolder, secondHolder]);

    state.resolveGroup?.({ revision: 5 as RevisionNumber, queued: 1 });
    await expect(pending).resolves.toEqual({ revision: 5, queued: 1 });

    // Late progress invoked on the server callback is not posted or heard.
    const countAfterReply = replies.length;
    state.reportHeld?.({ kind: "listing", revision: 6 });
    expect(replies).toHaveLength(countAfterReply);
    expect(heard).toHaveLength(2);

    // Late progress message fed directly to client.settle is also dropped.
    settle({
      type: "progress",
      id: callId as number,
      slot: 1,
      event: { kind: "listing", revision: 7 },
    });
    expect(heard).toHaveLength(2);
  });

  it("sends tell and send calls with id null and posts no reply", async () => {
    const seen: string[] = [];
    const { port, calls, replies, errors } = wire({
      onActivity: () => seen.push("activity"),
      onNudge: () => seen.push("nudge"),
      onStop: () => seen.push("stop"),
      onStepDown: (version) => seen.push(`step-down:${version}`),
      requestRetries: async () => {
        seen.push("retries");
      },
      requestResume: () => Promise.reject(new Error("ignored send rejection")),
    });

    expect(port.onActivity()).toBeUndefined();
    expect(port.onNudge()).toBeUndefined();
    expect(port.onStop()).toBeUndefined();
    expect(port.onStepDown("1.2.3")).toBeUndefined();
    await expect(port.requestRetries()).resolves.toBeUndefined();
    await expect(port.requestResume()).resolves.toBeUndefined();

    expect(calls.every((call) => call.id === null)).toBe(true);
    expect(replies).toEqual([]);
    expect(errors).toEqual([]);
    expect(seen).toEqual(["activity", "nudge", "stop", "step-down:1.2.3", "retries"]);
  });

  it("ignores an ask call delivered with id null and posts no reply", () => {
    let called = false;
    const { handle, replies, errors } = wire({
      requestSlowSuite: () => {
        called = true;
        return Promise.reject(new Error("no id"));
      },
    });

    handle({
      type: "call",
      method: "requestSlowSuite",
      id: null,
      args: [],
      sentAt: Date.now() as EpochMs,
    });

    expect(called).toBe(true);
    expect(replies).toEqual([]);
    expect(errors).toEqual([]);
  });

  it("rejects missing optional asks with PORT_METHODS[method].missing and ignores missing tells/sends", async () => {
    const { port, replies, errors } = wire({});

    // Missing tells and sends are silent no-ops.
    port.onNudge();
    await expect(port.requestRetries()).resolves.toBeUndefined();
    await expect(port.requestPromotion([], 1000)).resolves.toBeUndefined();
    await expect(port.requestFocus([], [], 1000)).resolves.toBeUndefined();
    await expect(port.requestResume()).resolves.toBeUndefined();
    expect(replies).toEqual([]);
    expect(errors).toEqual([]);

    // Missing optional asks reject with their declared missing text.
    await expect(port.requestGroup("slow", () => {})).rejects.toThrow(
      PORT_METHODS.requestGroup.missing,
    );
    await expect(port.requestHold()).rejects.toThrow(PORT_METHODS.requestHold.missing);
    await expect(port.requestRemoteSleep()).rejects.toThrow(
      PORT_METHODS.requestRemoteSleep.missing,
    );
    await expect(port.requestWrite(BATCH)).rejects.toThrow(PORT_METHODS.requestWrite.missing);
    await expect(port.requestImport(IMPORT_REQ)).rejects.toThrow(
      PORT_METHODS.requestImport.missing,
    );
    await expect(port.requestKeep(KEEP_REQ)).rejects.toThrow(PORT_METHODS.requestKeep.missing);
  });

  it("catches synchronous throws on ask, tell, and send without throwing out of rpcServer", async () => {
    const boom = () => {
      throw new Error("sync boom");
    };
    const { port, replies, errors } = wire({
      onNudge: boom,
      requestRetries: boom,
      requestSlowSuite: boom,
      requestFullSuite: boom,
    });

    // tell: reported to life.onError, no reply
    expect(() => port.onNudge()).not.toThrow();
    expect(errors.map((e) => e.message)).toEqual(["sync boom"]);

    // send: swallowed, no error reported, no reply
    await expect(port.requestRetries()).resolves.toBeUndefined();
    expect(errors).toHaveLength(1);
    expect(replies).toEqual([]);

    // ask: turned into an error reply (with LEGACY_STRING_ERROR on requestFullSuite)
    await expect(port.requestSlowSuite()).rejects.toThrow("sync boom");
    await expect(port.requestFullSuite({ force: false })).rejects.toThrow("Error: sync boom");
    expect(errors).toHaveLength(1);
  });

  it("records onWriteWait before running requestWrite and for no other method", async () => {
    const order: string[] = [];
    const { port, handle, writeWaits } = wire(
      {
        requestWrite: async () => {
          order.push("write");
        },
        requestSync: async () => ({ revision: 1 as RevisionNumber, readers: {} }),
      },
      {
        onWriteWait: (waitMs) => {
          order.push(`wait:${waitMs >= 0}`);
          writeWaits.push(waitMs);
        },
      },
    );

    await port.requestSync();
    expect(writeWaits).toEqual([]);

    await port.requestWrite(BATCH);
    expect(order).toEqual(["wait:true", "write"]);
    expect(writeWaits).toHaveLength(1);

    // Explicit past sentAt yields a wait >= elapsed time.
    handle({
      type: "call",
      method: "requestWrite",
      id: 999,
      args: [BATCH],
      sentAt: (Date.now() - 50) as EpochMs,
    });
    expect(writeWaits).toHaveLength(2);
    expect(writeWaits[1]).toBeGreaterThanOrEqual(40);
  });
});
