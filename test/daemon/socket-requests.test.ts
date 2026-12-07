import { describe, expect, it } from "vitest";
import { createHandlers, type HandlerContext } from "../../src/core/daemon/handlers.js";
import {
  lineLimit,
  MAX_LINE_BYTES,
  MAX_WRITE_LINE_BYTES,
  parseRequest,
} from "../../src/core/daemon/protocol.js";
import { SLOW_NOT_SUPPORTED } from "../../src/core/daemon/run-slow.js";
import {
  MAX_REQUESTS,
  SOCKET_REQUESTS,
  type SocketRequestTable,
} from "../../src/core/daemon/socket-requests.js";
import type {
  AbsolutePath,
  EpochMs,
  RelativePath,
  RevisionNumber,
  WorktreeId,
} from "../../src/core/types/common.js";
import type { DaemonPhase, DaemonRequest, DaemonResponse } from "../../src/core/types/daemon.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { FullSuiteCheckpoint } from "../../src/core/types/scheduler.js";

/*
 * Row 011-456 (card 6, wave 2): the socket's request table.
 * Pins compile-time exhaustiveness over `DaemonRequest["type"]`,
 * `parseRequest` and `lineLimit` for every request type, and the
 * `remembered` / `signal` builders' order and `MAX_REQUESTS` bound.
 */

const WORKTREE = "0123456789abcdef" as WorktreeId;
const HASH = "a".repeat(64);
const FILE_A: TestFileRef = { project: "", path: "test/a.test.ts" };

const EVERY_REQUEST: readonly {
  readonly type: DaemonRequest["type"];
  readonly wire: Record<string, unknown>;
  readonly expected: DaemonRequest;
  readonly longLine?: true;
}[] = [
  { type: "ping", wire: { type: "ping" }, expected: { type: "ping" } },
  { type: "nudge", wire: { type: "nudge" }, expected: { type: "nudge" } },
  { type: "retry", wire: { type: "retry" }, expected: { type: "retry" } },
  {
    type: "run-all",
    wire: { type: "run-all", force: true, observeIgnored: true, lane: "slow" },
    expected: { type: "run-all", force: true, observeIgnored: true, lane: "slow" },
  },
  {
    type: "run-all-status",
    wire: { type: "run-all-status", requestId: "r-1" },
    expected: { type: "run-all-status", requestId: "r-1" },
  },
  { type: "run-slow", wire: { type: "run-slow" }, expected: { type: "run-slow" } },
  {
    type: "run-slow-status",
    wire: { type: "run-slow-status", requestId: "r-2" },
    expected: { type: "run-slow-status", requestId: "r-2" },
  },
  {
    type: "run-group",
    wire: { type: "run-group", group: "lint" },
    expected: { type: "run-group", group: "lint" },
  },
  {
    type: "run-group-paths",
    wire: {
      type: "run-group-paths",
      group: "slow",
      paths: ["src/a.ts"],
      at: true,
      lead: true,
    },
    expected: {
      type: "run-group-paths",
      group: "slow",
      paths: ["src/a.ts" as RelativePath],
      at: true,
      lead: true,
    },
  },
  {
    type: "run-group-status",
    wire: { type: "run-group-status", requestId: "r-3" },
    expected: { type: "run-group-status", requestId: "r-3" },
  },
  {
    type: "sync",
    wire: { type: "sync", paths: ["src/a.ts"], read: "snapshot" },
    expected: { type: "sync", paths: ["src/a.ts" as RelativePath], read: "snapshot" },
  },
  {
    type: "sync-status",
    wire: { type: "sync-status", requestId: "r-4" },
    expected: { type: "sync-status", requestId: "r-4" },
  },
  {
    type: "promote",
    wire: {
      type: "promote",
      testFiles: [FILE_A],
      withinMs: 5_000,
      wakeCatchUp: true,
      selected: 2,
    },
    expected: {
      type: "promote",
      testFiles: [FILE_A],
      withinMs: 5_000,
      wakeCatchUp: true,
      selected: 2,
    },
  },
  {
    type: "focus",
    wire: { type: "focus", testFiles: [FILE_A], texts: ["case 1"], withinMs: 5_000 },
    expected: { type: "focus", testFiles: [FILE_A], texts: ["case 1"], withinMs: 5_000 },
  },
  { type: "stop", wire: { type: "stop" }, expected: { type: "stop" } },
  {
    type: "step-down",
    wire: { type: "step-down", version: "0.2.0" },
    expected: { type: "step-down", version: "0.2.0" },
  },
  { type: "hold", wire: { type: "hold" }, expected: { type: "hold" } },
  {
    type: "hold-status",
    wire: { type: "hold-status", requestId: "r-5" },
    expected: { type: "hold-status", requestId: "r-5" },
  },
  { type: "resume", wire: { type: "resume" }, expected: { type: "resume" } },
  {
    type: "lease",
    wire: {
      type: "lease",
      worktreeId: WORKTREE,
      holder: "hook",
      process: { pid: 123, startTime: 456, pidNamespace: null },
      token: "tok-1",
    },
    expected: {
      type: "lease",
      worktreeId: WORKTREE,
      holder: "hook",
      process: { pid: 123, startTime: 456, pidNamespace: null },
      token: "tok-1",
    },
  },
  {
    type: "release",
    wire: { type: "release", worktreeId: WORKTREE, token: "tok-1", leaving: true },
    expected: { type: "release", worktreeId: WORKTREE, token: "tok-1", leaving: true },
  },
  {
    type: "write",
    wire: {
      type: "write",
      worktreeId: WORKTREE,
      storeSchema: 7,
      token: null,
      release: false,
      batch: { sqls: ["INSERT INTO t VALUES (?)"], rows: [[0, "v"]] },
      kind: "edit",
      splittable: true,
      seq: "s-1",
    },
    expected: {
      type: "write",
      worktreeId: WORKTREE,
      storeSchema: 7,
      token: null,
      release: false,
      batch: { sqls: ["INSERT INTO t VALUES (?)"], rows: [[0, "v"]] },
      kind: "edit",
      splittable: true,
      seq: "s-1",
    },
    longLine: true,
  },
  {
    type: "write-status",
    wire: { type: "write-status", requestId: "r-6" },
    expected: { type: "write-status", requestId: "r-6" },
  },
  {
    type: "write-cancel",
    wire: { type: "write-cancel", worktreeId: WORKTREE, seq: "s-1" },
    expected: { type: "write-cancel", worktreeId: WORKTREE, seq: "s-1" },
  },
  {
    type: "import",
    wire: {
      type: "import",
      worktreeId: WORKTREE,
      storeSchema: 7,
      file: "/tmp/export.json",
      fileHash: HASH,
      dryRun: false,
    },
    expected: {
      type: "import",
      worktreeId: WORKTREE,
      storeSchema: 7,
      file: "/tmp/export.json",
      fileHash: HASH,
      dryRun: false,
    },
  },
  {
    type: "import-status",
    wire: { type: "import-status", requestId: "r-7" },
    expected: { type: "import-status", requestId: "r-7" },
  },
  {
    type: "keep",
    wire: {
      type: "keep",
      id: "k-1",
      worktreeId: WORKTREE,
      storeSchema: 7,
      write: {
        kind: "seen",
        seen: [{ ref: FILE_A, add: ["src/a.ts"], direct: [], modules: [] }],
      },
    },
    expected: {
      type: "keep",
      id: "k-1",
      worktreeId: WORKTREE,
      storeSchema: 7,
      write: {
        kind: "seen",
        seen: [{ ref: FILE_A, add: ["src/a.ts" as RelativePath], direct: [], modules: [] }],
      },
    },
    longLine: true,
  },
  {
    type: "keep-status",
    wire: { type: "keep-status", requestId: "r-8" },
    expected: { type: "keep-status", requestId: "r-8" },
  },
  {
    type: "commit-ask",
    wire: {
      type: "commit-ask",
      owner: "ask-1",
      changed: ["src/a.ts"],
      named: ["test/a.test.ts"],
      allMissing: false,
      root: "/repo",
    },
    expected: {
      type: "commit-ask",
      owner: "ask-1",
      changed: ["src/a.ts" as RelativePath],
      named: ["test/a.test.ts" as RelativePath],
      allMissing: false,
      root: "/repo" as AbsolutePath,
    },
    longLine: true,
  },
  {
    type: "commit-read",
    wire: { type: "commit-read", owners: ["ask-1"] },
    expected: { type: "commit-read", owners: ["ask-1"] },
  },
  { type: "commit-wake", wire: { type: "commit-wake" }, expected: { type: "commit-wake" } },
  { type: "remote-sleep", wire: { type: "remote-sleep" }, expected: { type: "remote-sleep" } },
  {
    type: "remote-sleep-status",
    wire: { type: "remote-sleep-status", requestId: "r-9" },
    expected: { type: "remote-sleep-status", requestId: "r-9" },
  },
  {
    type: "exec-begin",
    wire: { type: "exec-begin", token: "hold-1" },
    expected: { type: "exec-begin", token: "hold-1" },
  },
  {
    type: "exec-begin-status",
    wire: { type: "exec-begin-status", requestId: "r-10" },
    expected: { type: "exec-begin-status", requestId: "r-10" },
  },
  {
    type: "exec-end",
    wire: { type: "exec-end", token: "hold-1" },
    expected: { type: "exec-end", token: "hold-1" },
  },
  {
    type: "exec-end-status",
    wire: { type: "exec-end-status", requestId: "r-11" },
    expected: { type: "exec-end-status", requestId: "r-11" },
  },
];

function stubContext(
  overrides: Partial<HandlerContext> = {},
  phaseRef: { value: DaemonPhase } = { value: "ready" },
): { context: HandlerContext; events: string[] } {
  const events: string[] = [];
  const checkpoint: FullSuiteCheckpoint = {
    id: "cp-1",
    worktreeId: WORKTREE,
    revision: 1 as RevisionNumber,
    kind: "run-all",
    testFiles: [FILE_A],
    startedAt: 1 as EpochMs,
    completedAt: null,
    end: null,
    lane: "fast",
    owner: "cp-owner",
  };
  const context: HandlerContext = {
    worktreeId: WORKTREE,
    root: "/" as AbsolutePath,
    squealVersion: "0.1.0",
    startedAt: 1 as EpochMs,
    token: "t",
    phase: () => phaseRef.value,
    requestFullSuite: async () => {
      events.push("requestFullSuite");
      return checkpoint;
    },
    onActivity: () => {
      events.push("onActivity");
    },
    onStop: () => {
      events.push("onStop");
    },
    onStepDown: () => {
      events.push("onStepDown");
    },
    ...overrides,
  };
  return { context, events };
}

describe("SOCKET_REQUESTS", () => {
  it("fails typecheck when a DaemonRequest type has no entry", () => {
    const { ping: _omitted, ...incomplete } = SOCKET_REQUESTS;
    // @ts-expect-error -- SocketRequestTable requires every DaemonRequest["type"]
    const checked: SocketRequestTable = incomplete;
    expect(_omitted).toBeDefined();
    expect(checked).toBeDefined();
  });

  it("lists every DaemonRequest type with longLine on write, keep and commit-ask only", () => {
    expect(Object.keys(SOCKET_REQUESTS).sort()).toEqual(EVERY_REQUEST.map((r) => r.type).sort());
    const longTypes = Object.entries(SOCKET_REQUESTS)
      .filter(([, entry]) => entry.longLine === true)
      .map(([type]) => type)
      .sort();
    expect(longTypes).toEqual(["commit-ask", "keep", "write"]);
  });
});

describe("parseRequest and lineLimit from SOCKET_REQUESTS", () => {
  it.each(EVERY_REQUEST)(
    "parses $type and applies its line limit",
    ({ wire, expected, longLine }) => {
      const line = JSON.stringify(wire);
      expect(parseRequest(line)).toEqual(expected);
      // `lineLimit` matches the JSON prefix `{"type":"<type>",...}`.
      const withTrailing = `{"type":${JSON.stringify(wire.type)},"x":1}`;
      expect(lineLimit(withTrailing)).toBe(longLine ? MAX_WRITE_LINE_BYTES : MAX_LINE_BYTES);
    },
  );

  it("rejects malformed JSON, non-objects, unknown types and prototype keys", () => {
    expect(parseRequest("{")).toBe("request is not valid JSON");
    expect(parseRequest("null")).toBe("request is not a JSON object");
    expect(parseRequest("42")).toBe("request is not a JSON object");
    expect(parseRequest("[]")).toBe("unknown request type undefined");
    expect(parseRequest('{"type":"bogus"}')).toBe('unknown request type "bogus"');
    expect(parseRequest('{"type":"toString"}')).toBe('unknown request type "toString"');
    expect(parseRequest('{"type":"constructor"}')).toBe('unknown request type "constructor"');
    expect(parseRequest('{"type":"__proto__"}')).toBe('unknown request type "__proto__"');
    expect(parseRequest('{"type":7}')).toBe("unknown request type 7");
  });

  it("preserves validation errors and defaults", () => {
    expect(parseRequest('{"type":"run-all"}')).toEqual({ type: "run-all", force: false });
    expect(parseRequest('{"type":"run-all","force":"yes"}')).toBe('"force" must be true or false');
    expect(parseRequest('{"type":"run-all","lane":"other"}')).toBe(
      '"lane" must be "fast" or "slow"',
    );
    expect(parseRequest('{"type":"sync"}')).toEqual({ type: "sync" });
    expect(parseRequest('{"type":"sync","read":"wait"}')).toEqual({ type: "sync" });
    expect(parseRequest('{"type":"sync","read":"bad"}')).toBe(
      '"read" must be "snapshot" or "wait"',
    );
    expect(parseRequest('{"type":"commit-read"}')).toEqual({ type: "commit-read" });
    expect(parseRequest('{"type":"run-all-status","requestId":1}')).toBe(
      '"requestId" must be a string',
    );
    expect(parseRequest('{"type":"step-down","version":1}')).toBe('"version" must be a string');
    expect(parseRequest('{"type":"run-group","group":""}')).toBe(
      '"group" must be a non-empty string',
    );
    expect(parseRequest('{"type":"focus","testFiles":[],"texts":[],"withinMs":1}')).toBe(
      '"texts" must be a list of non-empty strings',
    );
    expect(lineLimit('{"type":"unknown",')).toBe(MAX_LINE_BYTES);
    expect(lineLimit('{"type":"write"}')).toBe(MAX_LINE_BYTES);
  });
});

describe("remembered and signal builders", () => {
  it("checks stopping before capability and activity on remembered requests", () => {
    const phase = { value: "stopping" as DaemonPhase };
    const { context, events } = stubContext({}, phase);
    const handle = createHandlers(context);

    expect(handle({ type: "sync" })).toEqual({
      schemaVersion: 1,
      ok: false,
      error: "daemon is stopping",
    });
    expect(handle({ type: "hold" })).toEqual({
      schemaVersion: 1,
      ok: false,
      error: "daemon is stopping",
    });
    expect(handle({ type: "remote-sleep" })).toEqual({
      schemaVersion: 1,
      ok: false,
      error: "daemon is stopping",
    });
    expect(events).toEqual([]);

    phase.value = "ready";
    expect(handle({ type: "sync" })).toEqual({
      schemaVersion: 1,
      ok: false,
      error: "this daemon cannot sync",
    });
    expect(events).toEqual([]);
  });

  it("defers absent run-slow after recording activity and remembering the request", async () => {
    const { context, events } = stubContext();
    const handle = createHandlers(context);

    const first = handle({ type: "run-slow" });
    expect(first).toMatchObject({ ok: true, type: "run-slow", requested: null, error: null });
    expect(events).toEqual(["onActivity"]);
    const requestId = (first as Extract<DaemonResponse, { type: "run-slow" }>).requestId;

    await Promise.resolve();
    expect(handle({ type: "run-slow-status", requestId })).toMatchObject({
      ok: true,
      type: "run-slow",
      requestId,
      requested: null,
      error: SLOW_NOT_SUPPORTED,
    });
  });

  it("evicts past MAX_REQUESTS per request type without disturbing other types", () => {
    const { context } = stubContext({
      requestSync: async () => ({ revision: 1 as RevisionNumber }),
      requestHold: async () => true,
    });
    const handle = createHandlers(context);

    const holdFirst = handle({ type: "hold" }) as Extract<DaemonResponse, { type: "hold" }>;
    const syncIds: string[] = [];
    for (let i = 0; i < MAX_REQUESTS + 1; i++) {
      const answer = handle({ type: "sync" }) as Extract<DaemonResponse, { type: "sync" }>;
      syncIds.push(answer.requestId);
    }

    const [firstSyncId = "", secondSyncId = ""] = syncIds;
    expect(handle({ type: "sync-status", requestId: firstSyncId })).toEqual({
      schemaVersion: 1,
      ok: false,
      error: `unknown request id ${firstSyncId}`,
    });
    expect(handle({ type: "sync-status", requestId: secondSyncId })).toMatchObject({
      ok: true,
      type: "sync",
      requestId: secondSyncId,
    });
    expect(handle({ type: "hold-status", requestId: holdFirst.requestId })).toMatchObject({
      ok: true,
      type: "hold",
      requestId: holdFirst.requestId,
    });
  });

  it("checks capability before activity on signals and keeps activity off when false", () => {
    const { context, events } = stubContext({
      requestResume: async () => {
        events.push("requestResume");
      },
      requestFocus: async () => {
        events.push("requestFocus");
      },
    });
    const handle = createHandlers(context);

    expect(handle({ type: "promote", testFiles: [FILE_A], withinMs: 1_000 })).toEqual({
      schemaVersion: 1,
      ok: false,
      error: "this daemon cannot promote",
    });
    expect(events).toEqual([]);

    expect(handle({ type: "resume" })).toMatchObject({ ok: true, type: "resume" });
    expect(events).toEqual(["requestResume"]);

    expect(
      handle({ type: "focus", testFiles: [FILE_A], texts: ["a"], withinMs: 1_000 }),
    ).toMatchObject({ ok: true, type: "focus" });
    expect(events).toEqual(["requestResume", "onActivity", "requestFocus"]);
  });

  it("ignores non-Promise return values from void signal callbacks", () => {
    const log: string[] = [];
    const { context } = stubContext({
      // Arrow shorthand returning a number from `Array.prototype.push`
      onNudge: () => log.push("nudge"),
      onStop: () => log.push("stop"),
    });
    const handle = createHandlers(context);

    expect(handle({ type: "nudge" })).toMatchObject({ ok: true, type: "nudge" });
    expect(handle({ type: "stop" })).toMatchObject({ ok: true, type: "stop" });
    expect(log).toEqual(["nudge", "stop"]);
  });
});
