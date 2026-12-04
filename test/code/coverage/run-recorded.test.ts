import { createHash } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { COVERAGE_RECORD_VERSION } from "../../../src/core/code/coverage/record.js";
import { RECORDED_RUNS_LIMIT, RecordedRuns } from "../../../src/core/code/coverage/recorded.js";
import type { CoveredFile, ResultAtKey } from "../../../src/core/code/coverage/types.js";
import {
  type CoverageWriterOptions,
  createCoverageWriter,
} from "../../../src/core/code/coverage/writer.js";
import { testFileId } from "../../../src/core/keys/reverse-index.js";
import type { CheckKey, TestFileRef } from "../../../src/core/types/keys.js";
import { commonDir, ON, open } from "../helpers.js";

/*
 * Row 015-130 (wave 43 C1): the scheduler tells the coverage writer, once a
 * run's record committed, the key it stored each test file's results under
 * (`runRecorded`). A file stored under none gets no record and no drop,
 * whether its payload is queued, waiting, mapping or still to come; one
 * stored under a key is stored there while its result is still the run's,
 * even once the file moved to another key; a run never told waits for its
 * result as before.
 */

const dirs: string[] = [];
afterEach(() => {
  for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});

const k = (text: string) => text as CheckKey;
const ref = (path: string): TestFileRef => ({ project: "", path: path as never });

/** A payload of `test` that ran its one source, with a children's directory when asked. */
function payloadFile(test: string, children = false): CoveredFile {
  const dir = mkdtempSync(join(tmpdir(), "sq-run-recorded-"));
  dirs.push(dir);
  const text = "f();\n";
  const path = join(dir, "a.js");
  writeFileSync(path, text);
  const payload = join(dir, "payload.json");
  const ranges = [{ startOffset: 0, endOffset: text.length, count: 1 }];
  writeFileSync(
    payload,
    JSON.stringify({
      result: [{ url: `file://${path}`, functions: [{ functionName: "", ranges }] }],
    }),
  );
  const sha1 = createHash("sha1").update(text).digest("hex");
  const file: CoveredFile = {
    testFile: ref(test),
    payload,
    sources: new Map([[path, { path: "a.js" as never, code: text, map: null, sha1 }]]),
  };
  if (!children) return file;
  const childDir = join(dir, "children");
  mkdirSync(childDir);
  writeFileSync(join(childDir, "child.json"), JSON.stringify({ result: [] }));
  return { ...file, children: { root: dir, dir: childDir } };
}

const stored = (...entries: [string, CheckKey | null][]) =>
  new Map(entries.map(([path, key]) => [testFileId(ref(path)), key]));

interface Setup {
  readonly resultKey?: CoverageWriterOptions["resultKey"];
  readonly resultAtKey?: CoverageWriterOptions["resultAtKey"];
  readonly waitsMs?: readonly number[];
  readonly now?: () => number;
}

function writer(setup: Setup = {}) {
  const dir = commonDir();
  const notes: string[] = [];
  const logs: string[] = [];
  const w = createCoverageWriter({
    commonDir: dir,
    format: "sha1",
    policy: () => ON,
    resultKey: setup.resultKey ?? (() => undefined),
    ...(setup.resultAtKey === undefined ? {} : { resultAtKey: setup.resultAtKey }),
    log: (text) => logs.push(text),
    note: (text) => notes.push(text),
    waitsMs: setup.waitsMs ?? [0, 60_000],
    ...(setup.now === undefined ? {} : { now: setup.now as () => never }),
    worker: null,
  });
  const has = (key: string) =>
    open(dir).coverage.has({ resultKey: key, providerVersion: COVERAGE_RECORD_VERSION });
  const storedAt = (key: string) =>
    open(dir).coverage.storedAt({ resultKey: key, providerVersion: COVERAGE_RECORD_VERSION });
  return { w, notes, logs, has, storedAt };
}

describe("the coverage writer's recorded runs (row 015-130)", () => {
  it("a run stored under no key: a queued, a waiting and a late payload are deleted, never mapped, never dropped", async () => {
    const { w, notes, has } = writer();
    const queued = payloadFile("q.test.js", true);
    const held = payloadFile("h.test.js", true);
    // `h` maps and waits a minute for its result; `q` is told before its turn.
    w.collected({ runId: "r0", files: [held] });
    await until(() => !existsSync(held.payload));
    expect(w.busy()).toBe(true);
    w.collected({ runId: "r1", files: [queued] });
    w.runRecorded("r1", stored(["q.test.js", null]));
    w.runRecorded("r0", stored(["h.test.js", null]));
    await w.idle();
    expect(w.busy()).toBe(false);
    for (const file of [queued, held]) {
      expect(existsSync(file.payload)).toBe(false);
      expect(existsSync(file.children?.dir ?? "")).toBe(false);
    }

    // Told before its payload came: `collected` and `recordMapped` keep nothing.
    w.runRecorded("r2", stored(["late.test.js", null], ["mapped.test.js", null]));
    const late = payloadFile("late.test.js", true);
    w.collected({ runId: "r2", files: [late] });
    expect(existsSync(late.payload)).toBe(false);
    expect(existsSync(late.children?.dir ?? "")).toBe(false);
    w.recordMapped("r2", ref("mapped.test.js"), { sources: [], unread: [] } as never);
    expect(w.busy()).toBe(false);
    await w.idle();
    await w.close();
    expect(w.dropped()).toEqual({});
    expect(notes).toEqual([]);
    expect(has("anything")).toBe(false);
  });

  it("a run stored under no key once the loop took its job, before its map: discarded unmapped", async () => {
    const { w, notes } = writer();
    const file = payloadFile("m.test.js");
    w.collected({ runId: "r", files: [file] });
    // Told in the same tick, before the paced loop maps the job it already took.
    await Promise.resolve();
    w.runRecorded("r", stored(["m.test.js", null]));
    await w.idle();
    await w.close();
    expect(existsSync(file.payload)).toBe(false);
    expect(w.dropped()).toEqual({});
    expect(notes).toEqual([]);
  });

  it("a run stored under a key: a waiting record wakes at once and is stored there, though the file moved on", async () => {
    // The file's current key holds a newer run's result: `resultKey` finds none of this run's.
    const at: [string, CheckKey][] = [];
    const { w, notes, has } = writer({
      resultAtKey: (runId, _file, key) => {
        at.push([runId, key]);
        return "ours";
      },
    });
    const file = payloadFile("a.test.js");
    w.collected({ runId: "r", files: [file] });
    // Mapped (the map deletes the payload), then waiting a minute for its result.
    await until(() => !existsSync(file.payload));
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(w.busy()).toBe(true);
    const started = Date.now();
    w.runRecorded("r", stored(["a.test.js", k("old-key")]));
    await w.idle();
    // Woken, not after its minute's wait.
    expect(Date.now() - started).toBeLessThan(30_000);
    await w.close();
    expect(at).toEqual([["r", "old-key"]]);
    expect(has("old-key")).toBe(true);
    expect(w.dropped()).toEqual({});
    expect(notes).toEqual([]);
  });

  it("a key told before the payload: stored there with no result lookup; without resultAtKey the key is taken as is", async () => {
    let lookups = 0;
    const { w, has } = writer({
      resultKey: () => {
        lookups++;
        return undefined;
      },
    });
    w.runRecorded("r", stored(["a.test.js", k("told")]));
    w.collected({ runId: "r", files: [payloadFile("a.test.js")] });
    await w.idle();
    await w.close();
    expect(lookups).toBe(0);
    expect(has("told")).toBe(true);
    expect(w.dropped()).toEqual({});
  });

  it("replaced: a newer run's record at the key stays, and the older run's is discarded with no drop", async () => {
    const owner = new Map<string, string>([["k", "r2"]]);
    let clock = 1_000;
    const { w, notes, storedAt } = writer({
      now: () => clock,
      resultAtKey: (runId, _file, key): ResultAtKey =>
        owner.get(key) === runId ? "ours" : owner.has(key) ? "replaced" : "missing",
    });
    // The newer run's record lands first.
    w.runRecorded("r2", stored(["a.test.js", k("k")]));
    w.collected({ runId: "r2", files: [payloadFile("a.test.js")] });
    await w.idle();
    expect(storedAt("k")).toBe(1_000);
    clock = 2_000;
    w.runRecorded("r1", stored(["a.test.js", k("k")]));
    const older = payloadFile("a.test.js");
    w.collected({ runId: "r1", files: [older] });
    await w.idle();
    await w.close();
    expect(storedAt("k")).toBe(1_000);
    expect(existsSync(older.payload)).toBe(false);
    expect(w.dropped()).toEqual({});
    expect(notes).toEqual([]);
  });

  it("missing at the told key, or a run never told: a genuine no-result drop and its note", async () => {
    const { w, notes, logs } = writer({ resultAtKey: () => "missing", waitsMs: [0, 5] });
    w.runRecorded("r", stored(["a.test.js", k("k")]));
    w.collected({ runId: "r", files: [payloadFile("a.test.js")] });
    w.collected({ runId: "untold", files: [payloadFile("b.test.js")] });
    await w.idle();
    await w.close();
    expect(w.dropped()).toEqual({ "no-result": 2 });
    expect(notes.length).toBeGreaterThan(0);
    expect(logs).toEqual(
      expect.arrayContaining([
        "coverage: no result of run r for a.test.js",
        "coverage: no result of run untold for b.test.js",
      ]),
    );
  });

  it("a file the run's record does not name waits for resultKey as before", async () => {
    const { w, has } = writer({ resultKey: () => k("found") });
    w.runRecorded("r", stored(["other.test.js", null]));
    w.collected({ runId: "r", files: [payloadFile("a.test.js")] });
    await w.idle();
    await w.close();
    expect(has("found")).toBe(true);
    expect(w.dropped()).toEqual({});
  });

  it("remembers the last RECORDED_RUNS_LIMIT runs, the oldest forgotten first", async () => {
    const runs = new RecordedRuns();
    for (let i = 0; i <= RECORDED_RUNS_LIMIT; i++)
      runs.record(`r${i}`, stored(["a.test.js", null]));
    expect(runs.size).toBe(RECORDED_RUNS_LIMIT);
    expect(runs.storedKey("r0", ref("a.test.js"))).toBeUndefined();
    expect(runs.storedKey("r1", ref("a.test.js"))).toBeNull();
    // Told again, a run is the newest.
    runs.record("r1", stored(["a.test.js", k("k")]));
    runs.record("r-new", stored());
    expect(runs.storedKey("r1", ref("a.test.js"))).toBe("k");
    expect(runs.storedKey("r2", ref("a.test.js"))).toBeUndefined();

    // The writer forgets too: a payload of a forgotten run waits for its result again.
    const { w } = writer({ waitsMs: [0] });
    for (let i = 0; i <= RECORDED_RUNS_LIMIT; i++)
      w.runRecorded(`r${i}`, stored(["a.test.js", null]));
    w.collected({ runId: "r0", files: [payloadFile("a.test.js")] });
    w.collected({ runId: "r1", files: [payloadFile("a.test.js")] });
    await w.idle();
    await w.close();
    expect(w.dropped()).toEqual({ "no-result": 1 });
  });
});

async function until(holds: () => boolean, ms = 10_000): Promise<void> {
  const end = Date.now() + ms;
  while (!holds()) {
    if (Date.now() > end) throw new Error("timed out");
    await new Promise((resolve) => setTimeout(resolve, 5));
  }
}
