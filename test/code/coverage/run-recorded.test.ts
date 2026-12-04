import { createHash } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { COVERAGE_RECORD_VERSION } from "../../../src/core/code/coverage/record.js";
import { RECORDED_RUNS_LIMIT, RecordedRuns } from "../../../src/core/code/coverage/recorded.js";
import {
  mainStoreResultAtKey,
  mainStoreResultKey,
} from "../../../src/core/code/coverage/runtime.js";
import type { CoveredFile, ResultAtKey } from "../../../src/core/code/coverage/types.js";
import {
  type CoverageWriterOptions,
  createCoverageWriter,
} from "../../../src/core/code/coverage/writer.js";
import { testFileId } from "../../../src/core/keys/reverse-index.js";
import type { WorktreeId } from "../../../src/core/types/common.js";
import type { CheckKey, TestFileRef } from "../../../src/core/types/keys.js";
import { RUN_MISSING } from "../../helpers/baseline.js";
import {
  type CatchUpFile,
  type CatchUpOptions,
  type CatchUpSide,
  catchUpRepo,
  catchUpSide,
} from "../../scheduler/catch-up-fixture.js";
import { focus, focusing } from "../../scheduler/focused-fixture.js";
import { observing } from "../../scheduler/one-write-path-fixture.js";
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

/*
 * The scheduler's side (real `createScheduler`, `TierRecords`, the main
 * store and `mainStoreResultAtKey`): each completed file of a run gives a
 * payload as the runner's report is built, before its record, as an
 * adapter's `collected` does.
 */

interface Covered {
  readonly side: CatchUpSide;
  readonly w: ReturnType<typeof createCoverageWriter>;
  readonly notes: string[];
  readonly has: (key: CheckKey) => boolean;
  /** Each run's id, in order. */
  readonly runIds: string[];
  /** Each run's stored keys, as the scheduler told them. */
  readonly told: Map<string, ReadonlyMap<string, CheckKey | null>>;
  /** Each run's payloads, by run id. */
  readonly payloads: Map<string, CoveredFile[]>;
  /** The key `path` is at now in the side's main store. */
  keyOf(path: string): CheckKey | null | undefined;
}

/** A side of `files` whose coverage writer the scheduler tells; `root` prepares its main worktree. */
function covered(
  files: readonly CatchUpFile[],
  options: Partial<CatchUpOptions> & { root?: (main: string) => void } = {},
): Covered {
  const repo = catchUpRepo(files, ["notes.md"]);
  options.root?.(repo.main);
  const told = new Map<string, ReadonlyMap<string, CheckKey | null>>();
  let w: ReturnType<typeof createCoverageWriter> | null = null;
  // The fixture's options name no `onRunRecorded`; the scheduler takes the rest as given.
  const scheduler = {
    onRunRecorded: (runId: string, keys: ReadonlyMap<string, CheckKey | null>) => {
      told.set(runId, keys);
      w?.runRecorded(runId, keys);
    },
  } as unknown as NonNullable<CatchUpOptions["scheduler"]>;
  const side = catchUpSide(repo, repo.main, {
    files,
    hostSlots: 4,
    policy: RUN_MISSING,
    ...options,
    scheduler,
  });
  const dir = commonDir();
  const notes: string[] = [];
  const worktreeId = side.worktreeId as WorktreeId;
  w = createCoverageWriter({
    commonDir: dir,
    format: "sha1",
    policy: () => ON,
    resultKey: mainStoreResultKey(side.store, worktreeId),
    resultAtKey: mainStoreResultAtKey(side.store, worktreeId),
    log: () => {},
    note: (text) => notes.push(text),
    waitsMs: [0, 250, 1_000, 5_000],
    worker: null,
  });
  const writer = w;
  const runIds: string[] = [];
  const payloads = new Map<string, CoveredFile[]>();
  return {
    side,
    w: writer,
    notes,
    runIds,
    told,
    payloads,
    has: (key) =>
      open(dir).coverage.has({ resultKey: key, providerVersion: COVERAGE_RECORD_VERSION }),
    keyOf: (path) => side.store.testFileKeys.list(worktreeId, [ref(path)])[0]?.key,
  };
}

/** Each run of `c`'s runner gives its completed files' payloads, handed over unless `hand` is false. */
function collecting(c: Covered, hand = true): void {
  const { runner } = c.side;
  const run = runner.run.bind(runner);
  runner.run = async (refs, options) => {
    const report = await run(refs, options);
    c.runIds.push(options.runId);
    const files = report.completedFiles.map((f) => payloadFile(f.path));
    c.payloads.set(options.runId, files);
    if (hand) c.w.collected({ runId: options.runId, files });
    return report;
  };
}

/** The run id of each result stored under `key`. */
const runsAt = (c: Covered, key: CheckKey) =>
  new Set(c.side.store.results.byKey(key, 0).map((r) => r.provenance.runId));

describe("the scheduler tells the coverage writer each run's stored keys (row 015-130)", {
  timeout: 120_000,
}, () => {
  const A = "test/a.test.ts";

  it("first-seen: the run that re-runs stores nothing and its coverage is cancelled; the re-run's is stored", async () => {
    const LISTED = "ignored/list";
    const c = covered([{ path: A, ms: 1, imports: [] }], {
      root: (main) => {
        mkdirSync(join(main, ".git/info"), { recursive: true });
        writeFileSync(join(main, ".git/info/exclude"), "ignored/\n");
        mkdirSync(join(main, LISTED), { recursive: true });
        writeFileSync(join(main, LISTED, "a.json"), "a\n");
      },
    });
    // The run lists a directory first seen during it: nothing stored, and the file runs again.
    observing(c.side, { observed: { [A]: { paths: [], directories: [LISTED] } } });
    collecting(c);
    await c.side.scheduler.start();
    await c.side.quiet();
    await c.w.idle();
    await c.side.scheduler.close();
    await c.w.close();

    expect(c.runIds).toHaveLength(2);
    const [first, second] = c.runIds as [string, string];
    expect(c.told.get(first)?.get(testFileId(ref(A)))).toBeNull();
    const key = c.keyOf(A) as CheckKey;
    expect(c.told.get(second)?.get(testFileId(ref(A)))).toBe(key);
    expect(runsAt(c, key)).toEqual(new Set([second]));
    expect(c.has(key)).toBe(true);
    expect(c.w.dropped()).toEqual({});
    expect(c.notes).toEqual([]);
    for (const file of c.payloads.get(first) ?? []) expect(existsSync(file.payload)).toBe(false);
  });

  it("a focused tier stores nothing under a key: its coverage is cancelled with no drop", async () => {
    const c = covered([{ path: A, ms: 1, imports: [] }], {
      policy: { baseline: { onStart: "lookup-only" } },
    });
    focusing(c.side);
    collecting(c);
    await c.side.scheduler.start();
    await c.side.quiet();
    await focus(c.side, [ref(A)], ["runs"], 60_000);
    await c.side.quiet();
    await c.w.idle();
    await c.side.scheduler.close();
    await c.w.close();

    const focused = c.runIds.at(-1) as string;
    expect(c.told.get(focused)).toEqual(new Map([[testFileId(ref(A)), null]]));
    for (const file of c.payloads.get(focused) ?? []) expect(existsSync(file.payload)).toBe(false);
    expect(c.w.dropped()).toEqual({});
    expect(c.notes).toEqual([]);
  });

  it("an edit moves the file's key after its run's record committed: that run's coverage is still stored at its key", async () => {
    const c = covered([{ path: A, ms: 1, imports: ["src/a.ts"] }]);
    collecting(c, false);
    await c.side.scheduler.start();
    await c.side.quiet();
    const [first] = c.runIds as [string];
    const before = c.keyOf(A) as CheckKey;
    expect(c.told.get(first)?.get(testFileId(ref(A)))).toBe(before);

    await c.side.edit("watch", "src/a.ts");
    await c.side.quiet();
    const after = c.keyOf(A) as CheckKey;
    expect(after).not.toBe(before);
    // The first run's payloads come only now, once the file is at its new key.
    for (const runId of c.runIds) {
      c.w.collected({ runId, files: c.payloads.get(runId) ?? [] });
    }
    await c.w.idle();
    await c.side.scheduler.close();
    await c.w.close();

    expect(runsAt(c, before).has(first)).toBe(true);
    expect(c.has(before)).toBe(true);
    expect(c.has(after)).toBe(true);
    expect(c.w.dropped()).toEqual({});
    expect(c.notes).toEqual([]);
  });
});
