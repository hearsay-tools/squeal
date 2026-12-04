import { existsSync, rmSync, writeFileSync } from "node:fs";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { DROPPED_TOPIC } from "../../../src/core/code/coverage/drops.js";
import { shareRecord } from "../../../src/core/code/coverage/parts.js";
import { COVERAGE_RECORD_VERSION } from "../../../src/core/code/coverage/record.js";
import {
  type CoverageWriterOptions,
  createCoverageWriter,
  SHUTDOWN_DRAIN_MS,
} from "../../../src/core/code/coverage/writer.js";
import { testFileId } from "../../../src/core/keys/reverse-index.js";
import type { CheckKey, TestFileRef } from "../../../src/core/types/keys.js";
import { commonDir, ON, open } from "../helpers.js";
import { type PayloadSet, payloads } from "./payloads.js";

/*
 * Row 015-132 (spec 015 D8, the human 2026-12-04, option A): at shutdown
 * the records' writer keeps storing the records of completed, stored
 * results for up to `drainMs`, unpaced, then drops the rest as `closed`
 * and its note says how many. A run that stored no result is still
 * discarded, never mapped.
 */

let set: PayloadSet | null = null;
beforeEach(() => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "setImmediate", "Date"], now: 1_000 });
  set = payloads(2, 5);
});
afterEach(() => {
  vi.useRealTimers();
  set?.cleanup();
  set = null;
});

const at = (resultKey: string) => ({ resultKey, providerVersion: COVERAGE_RECORD_VERSION });
const ref = (path: string): TestFileRef => ({ project: "", path });

function writer(options: Partial<CoverageWriterOptions> = {}) {
  const dir = commonDir();
  const store = open(dir);
  const notes: { text: string; topic: string }[] = [];
  const w = createCoverageWriter({
    commonDir: dir,
    format: "sha1",
    policy: () => ON,
    resultKey: (_run, testFile) => `key-${testFile.path}`,
    log: () => {},
    note: (text, topic) => notes.push({ text, topic }),
    worker: null,
    ...options,
  });
  return { w, notes, has: (key: string) => store.coverage.has(at(key)) };
}

/** Each result lookup takes `ms` by the clock, so the paced loop leaves a backlog. */
const slowLookup = (ms: number) => (_run: string, testFile: TestFileRef) => {
  vi.setSystemTime(Date.now() + ms);
  return `key-${testFile.path}`;
};

/** Closes `w` with `drainMs`, the timers run as needed; the clock's ms it took. */
async function closing(w: ReturnType<typeof writer>["w"], drainMs: number): Promise<number> {
  const began = Date.now();
  let done = false;
  const closed = w.close({ drainMs }).then(() => {
    done = true;
  });
  for (let i = 0; i < 200 && !done; i++) await vi.advanceTimersByTimeAsync(50);
  await closed;
  return Date.now() - began;
}

describe("the records' writer drains at shutdown (row 015-132)", () => {
  it("names the daemon's bound: 10 s", () => {
    expect(SHUTDOWN_DRAIN_MS).toBe(10_000);
  });

  it("closes at once with nothing to drain", async () => {
    const { w } = writer();
    const took = await closing(w, SHUTDOWN_DRAIN_MS);
    // One step of `closing`'s timers, never the bound.
    expect(took).toBeLessThanOrEqual(50);
    expect(w.busy()).toBe(false);
    expect(vi.getTimerCount()).toBe(0);
  });

  it("review B1: a pace wait in progress wakes when the drain starts, and close stays within its bound", async () => {
    let lookups = 0;
    const { w, notes, has } = writer({
      // The first lookup leaves a pace debt of 30 s, past the drain's bound.
      resultKey: (_run, testFile) => {
        if (++lookups === 1) vi.setSystemTime(Date.now() + 30_000);
        return `key-${testFile.path}`;
      },
    });
    const record = shareRecord({ v: 1, sources: [], unread: [] }, COVERAGE_RECORD_VERSION);
    w.recordMapped("run", ref("test/a.test.ts"), record);
    w.recordMapped("run", ref("test/b.test.ts"), record);
    // The first lookup ended; the next job waits for its pace.
    await vi.advanceTimersByTimeAsync(1);
    expect(lookups).toBe(1);
    const idle = w.idle();
    let ended = false;
    const began = Date.now();
    const closed = w.close({ drainMs: SHUTDOWN_DRAIN_MS }).then(() => {
      ended = true;
    });
    for (let i = 0; i < 10 && !ended; i++) await vi.advanceTimersByTimeAsync(1);
    expect(ended).toBe(true);
    await closed;
    await idle;
    expect(Date.now() - began).toBeLessThan(SHUTDOWN_DRAIN_MS);
    expect(lookups).toBe(2);
    expect(has("key-test/a.test.ts")).toBe(true);
    expect(has("key-test/b.test.ts")).toBe(true);
    expect(w.dropped()).toEqual({});
    expect(notes).toEqual([]);
    expect(vi.getTimerCount()).toBe(0);
  });

  it("stores a queued backlog of stored results at close, unpaced, instead of dropping it", async () => {
    const own = set as PayloadSet;
    const files = [1, 2, 3, 4, 5, 6].map((i) => own.file(`test/t${i}.test.ts`));
    const { w, notes, has } = writer({ resultKey: slowLookup(300) });
    w.collected({ runId: "run-1", files });
    // The first job is looked up; the paced loop holds the other five back.
    await vi.advanceTimersByTimeAsync(1);
    expect(w.busy()).toBe(true);

    const took = await closing(w, SHUTDOWN_DRAIN_MS);

    for (const file of files)
      expect(has(`key-${file.testFile.path}`), file.testFile.path).toBe(true);
    expect(w.dropped()).toEqual({});
    expect(notes).toEqual([]);
    // Unpaced: six lookups of 300 ms, no wait between them.
    expect(took).toBeLessThan(6 * 300 + 300);
  });

  it("without a bound, close drops the backlog as before", async () => {
    const own = set as PayloadSet;
    const files = [1, 2, 3].map((i) => own.file(`test/t${i}.test.ts`));
    const { w } = writer({ resultKey: slowLookup(300) });
    w.collected({ runId: "run-1", files });
    await vi.advanceTimersByTimeAsync(1);
    await closing(w, 0);
    expect(w.dropped()).toEqual({ closed: 2 });
  });

  it("past the bound drops the rest as closed, its note names the count, and close ends by the bound plus one file", async () => {
    const own = set as PayloadSet;
    const files = Array.from({ length: 10 }, (_, i) => own.file(`test/t${i}.test.ts`));
    const LOOKUP_MS = 3_000;
    const { w, notes, has } = writer({ resultKey: slowLookup(LOOKUP_MS) });
    w.collected({ runId: "run-1", files });
    await vi.advanceTimersByTimeAsync(1);

    const took = await closing(w, SHUTDOWN_DRAIN_MS);

    const stored = files.filter((file) => has(`key-${file.testFile.path}`)).length;
    expect(stored).toBeGreaterThan(1);
    expect(stored).toBeLessThan(files.length);
    expect(w.dropped()).toEqual({ closed: files.length - stored });
    expect(notes).toEqual([
      {
        text: expect.stringMatching(
          new RegExp(
            `^coverage: ${files.length - stored} completed test files got no record .*: ${files.length - stored} closed \\(`,
          ),
        ),
        topic: DROPPED_TOPIC,
      },
    ]);
    expect(took).toBeLessThanOrEqual(SHUTDOWN_DRAIN_MS + LOOKUP_MS);
    // Nothing is left to run after close.
    expect(vi.getTimerCount()).toBe(0);
  });

  it("still discards a run that stored no result, unmapped, while it drains the rest", async () => {
    const own = set as PayloadSet;
    const kept = own.file("test/kept.test.ts");
    const unstored = own.file("test/unstored.test.ts");
    // Mapped, this payload fails: a `map-error` drop would show it was mapped. Its own
    // bytes, not the link the others share.
    rmSync(unstored.payload);
    writeFileSync(unstored.payload, "{ not json");
    const { w, notes, has } = writer({ resultKey: slowLookup(300) });
    w.collected({ runId: "run-1", files: [own.file("test/first.test.ts"), kept, unstored] });
    await vi.advanceTimersByTimeAsync(1);
    w.runRecorded(
      "run-1",
      new Map<string, CheckKey | null>([
        [testFileId(ref("test/kept.test.ts")), "key-test/kept.test.ts"],
        [testFileId(ref("test/unstored.test.ts")), null],
      ]),
    );

    await closing(w, SHUTDOWN_DRAIN_MS);

    expect(has("key-test/first.test.ts")).toBe(true);
    expect(has("key-test/kept.test.ts")).toBe(true);
    expect(has("key-test/unstored.test.ts")).toBe(false);
    expect(existsSync(unstored.payload)).toBe(false);
    expect(w.dropped()).toEqual({});
    expect(notes).toEqual([]);
  });

  it("looks a record waiting for its result up once more at close, and waits no longer for one with none", async () => {
    const own = set as PayloadSet;
    const late = own.file("test/late.test.ts");
    const never = own.file("test/never.test.ts");
    const asked: string[] = [];
    const { w, notes, has } = writer({
      // The first look finds neither; by close the scheduler stored `late`'s result.
      resultKey: (_run, testFile) => {
        asked.push(testFile.path);
        const second = asked.filter((path) => path === testFile.path).length > 1;
        return second && testFile.path === "test/late.test.ts" ? "key-late" : undefined;
      },
      waitsMs: [0, 60_000],
    });
    w.collected({ runId: "run-1", files: [late, never] });
    // Both mapped and looked up once, now waiting a minute for their results.
    for (let i = 0; i < 20 && asked.length < 2; i++) await vi.advanceTimersByTimeAsync(50);
    expect(asked).toEqual(["test/late.test.ts", "test/never.test.ts"]);
    expect(w.busy()).toBe(true);

    const took = await closing(w, SHUTDOWN_DRAIN_MS);

    expect(has("key-late")).toBe(true);
    expect(w.dropped()).toEqual({ "no-result": 1 });
    expect(notes.map((n) => n.text)).toEqual([expect.stringContaining(": 1 no-result (")]);
    // Its result cannot come any more: close ends well before the bound.
    expect(took).toBeLessThan(1_000);
  });
});
