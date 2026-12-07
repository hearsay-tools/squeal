import { realpathSync } from "node:fs";
import { setTimeout as sleep, setImmediate as tick } from "node:timers/promises";
import { describe, expect, it } from "vitest";
import { ImportsSeen } from "../../src/core/shared/imports-seen.js";
import type { Timer } from "../../src/core/shared/look-again.js";
import {
  REKEY_COALESCE_MS,
  REKEY_MAX_WAIT_MS,
  type SharedReader,
  type SharedReaderOptions,
} from "../../src/core/shared/reader.js";
import { importRekeys } from "../../src/core/store/transfer-rekeys.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import { side } from "../scheduler/claims-fixture.js";
import { importedPasses } from "./daemon-kit.js";
import { DEV } from "./dormant-import-kit.js";
import { readerOf, scratch } from "./reader-kit.js";
import { cloneOf } from "./remote.js";
import { filesOf, INPUTS, READ, shortListRun } from "./short-list-kit.js";

/*
 * Row 018-86 (spec 018 D14 as amended 2026-12-07): a burst of list changes
 * re-keys the held import once, on a trailing timer of `REKEY_COALESCE_MS`
 * capped at `REKEY_MAX_WAIT_MS` from the burst's first change, not once per
 * change. Each re-key decodes the whole kept export: on Squawk's 0.1.774
 * daemons, 234 decodes of a 100 MB export in 5 minutes over one walk. A
 * nudge and `idle()` take the burst at once; `close()` drops it.
 */

const SLOW = { timeout: 60_000 } as const;
const LOOKUP_ONLY = { baseline: { onStart: "lookup-only" as const } };
const COUNT = 6;
const FILES = filesOf(COUNT);

/** A timer the test fires by hand. */
function handTimer() {
  const set: { ms: number; fire: () => void; live: boolean }[] = [];
  const timer: Timer = (ms, fire) => {
    const entry = { ms, fire, live: true };
    set.push(entry);
    return () => {
      entry.live = false;
    };
  };
  const pending = () => set.filter((t) => t.live).map((t) => t.ms);
  const fire = () => {
    const entry = set.find((t) => t.live);
    if (entry === undefined) throw new Error("no timer pending");
    entry.live = false;
    entry.fire();
  };
  /** The newest timer's callback, cancelled or not: a timer that fires anyway. */
  const last = () => {
    const entry = set.at(-1);
    if (entry === undefined) throw new Error("no timer set");
    return entry.fire;
  };
  return { timer, pending, fire, last };
}

/** The reader's re-keys of changed lists, each one a decode of the kept export. */
const rekeys = (logs: readonly string[]) =>
  logs.filter((l) => l.includes("files whose list changed here"));

/**
 * A lookup-only daemon of a clone at CI's commit, wired to its reader as
 * `daemon.ts` wires them, whose lists lacked `READ` at the import: each
 * file refused. `complete()` gives the reader's lists their whole content.
 * `listRead` is called at each read of a list once complete.
 */
async function refusedForAShortList(options: Partial<SharedReaderOptions> = {}) {
  const s = scratch();
  await shortListRun(s.remote, COUNT);
  const a = realpathSync(cloneOf(s, "main"));
  let told: SharedReader | null = null;
  const d = side(a, {
    count: COUNT,
    policy: { ...LOOKUP_ONLY, ...INPUTS },
    onListsChanged: (refs) => told?.listsChanged(refs),
  });
  d.runner.environment = DEV;
  const seen = new ImportsSeen(d.store);
  const retries: Promise<void>[] = [];
  const retry = async () => {
    await seen.take((projects, imports) => d.scheduler.requestImports(projects, imports));
    await d.scheduler.requestRetries();
  };
  await d.scheduler.start();
  await d.quiet();
  let short = true;
  let listRead: (ref: TestFileRef) => void = () => {};
  const own = (ref: TestFileRef) => d.scheduler.keyIndex()?.closure(ref)?.paths;
  const logs: string[] = [];
  const r = readerOf(a, {
    store: d.store,
    imported: () => void retries.push(retry()),
    closure: (ref) => {
      if (short) return own(ref)?.filter((path) => path !== READ);
      listRead(ref);
      return own(ref);
    },
    now: () => d.now(),
    log: (text) => logs.push(text),
    ...options,
  });
  told = r.reader;
  const settled = async () => {
    await r.reader.idle();
    await Promise.all(retries);
    await d.quiet();
  };
  await r.run();
  await settled();
  expect(importRekeys(d.store, d.worktreeId).map((row) => row.refused)).toEqual(
    FILES.map(() => "list"),
  );
  const complete = (onRead: (ref: TestFileRef) => void = () => {}) => {
    short = false;
    listRead = onRead;
  };
  return { d, r, logs, settled, complete };
}

describe("a burst of list changes re-keys the held import once (row 018-86)", SLOW, () => {
  it("coalesces changes told on separate turns into one re-key on the trailing timer", async () => {
    const hand = handTimer();
    const { d, r, logs, settled, complete } = await refusedForAShortList({ timer: hand.timer });
    complete();
    for (const file of FILES) {
      r.reader.listsChanged([file]);
      await tick();
    }
    expect(rekeys(logs), "nothing re-keyed while the burst lasts").toEqual([]);
    expect(hand.pending()).toEqual([REKEY_COALESCE_MS]);
    hand.fire();
    await settled();
    expect(rekeys(logs)).toHaveLength(1);
    expect(rekeys(logs)[0]).toContain(`re-keyed ${COUNT} of ${COUNT} files`);
    expect(importedPasses(d)).toBe(COUNT);
    expect(hand.pending()).toEqual([]);
  });

  it("re-keys no later than the cap from the burst's first change", async () => {
    const hand = handTimer();
    let at = 0;
    const { r, logs, settled, complete } = await refusedForAShortList({
      timer: hand.timer,
      now: () => 1_762_100_000_000 + at,
    });
    complete();
    const waits: number[] = [];
    for (const t of [0, 400, 800, 1_200, 1_600, 1_900, 2_100]) {
      at = t;
      r.reader.listsChanged([FILES[t % COUNT] as TestFileRef]);
      waits.push(...hand.pending());
    }
    expect(waits).toEqual([500, 500, 500, 500, 400, 100, 0]);
    hand.fire();
    await settled();
    expect(rekeys(logs)).toHaveLength(1);
    // A change after the re-key starts a new burst.
    at = 5_000;
    r.reader.listsChanged(FILES);
    expect(hand.pending()).toEqual([REKEY_COALESCE_MS]);
  });

  it("takes the options' coalesce and cap", async () => {
    const hand = handTimer();
    let at = 0;
    const { r, complete } = await refusedForAShortList({
      timer: hand.timer,
      now: () => 1_762_100_000_000 + at,
      rekeyCoalesceMs: 50,
      rekeyMaxWaitMs: 120,
    });
    complete();
    const waits: number[] = [];
    for (const t of [0, 40, 80, 110]) {
      at = t;
      r.reader.listsChanged(FILES);
      waits.push(...hand.pending());
    }
    expect(waits).toEqual([50, 50, 40, 10]);
    expect(REKEY_MAX_WAIT_MS).toBe(2_000);
  });

  it("waits on the timer, not back to back, for a change told while a re-key runs; idle() takes it", async () => {
    const hand = handTimer();
    let told = 0;
    let reads = 0;
    const { r, logs, settled, complete } = await refusedForAShortList({ timer: hand.timer });
    r.reader.listsChanged(FILES);
    // A walk lands while the re-key reads the first list.
    complete((ref) => {
      if (ref.path !== FILES[0]?.path) return;
      reads += 1;
      if (told > 0) return;
      told += 1;
      // Out of the re-key's call, as keying tells it.
      queueMicrotask(() => r.reader.listsChanged([ref]));
    });
    hand.fire();
    const ran = () => rekeys(logs).length === 1 && hand.pending().length > 0;
    for (const deadline = Date.now() + 5_000; !ran(); await sleep(5)) {
      if (Date.now() > deadline) throw new Error("no re-key armed after the one running");
    }
    // The loop ended: no second re-key ran back to back; one waits on the timer.
    const readsAfterFirst = reads;
    await sleep(20);
    expect(reads).toBe(readsAfterFirst);
    expect(told).toBe(1);
    expect(rekeys(logs)).toHaveLength(1);
    expect(hand.pending()).toEqual([REKEY_COALESCE_MS]);
    await settled();
    expect(hand.pending()).toEqual([]);
    expect(reads, "idle() ran the waiting re-key").toBeGreaterThan(readsAfterFirst);
    // Its list is the one the re-key compared: nothing more to decode.
    expect(rekeys(logs)).toHaveLength(1);
  });

  it("a nudge takes the burst at once", async () => {
    const hand = handTimer();
    const { r, logs, settled, complete } = await refusedForAShortList({ timer: hand.timer });
    complete();
    r.reader.listsChanged(FILES);
    expect(hand.pending()).toEqual([REKEY_COALESCE_MS]);
    r.reader.nudge();
    expect(hand.pending()).toEqual([]);
    await settled();
    expect(rekeys(logs)).toHaveLength(1);
  });

  it("idle() takes the burst at once", async () => {
    const hand = handTimer();
    const { d, r, logs, settled, complete } = await refusedForAShortList({ timer: hand.timer });
    complete();
    r.reader.listsChanged(FILES);
    expect(hand.pending()).toEqual([REKEY_COALESCE_MS]);
    await settled();
    expect(hand.pending()).toEqual([]);
    expect(rekeys(logs)).toHaveLength(1);
    expect(importedPasses(d)).toBe(COUNT);
  });

  it("close() drops the burst: no timer left, no re-key after it", async () => {
    const hand = handTimer();
    const { r, logs, settled, complete } = await refusedForAShortList({ timer: hand.timer });
    complete();
    r.reader.listsChanged(FILES);
    expect(hand.pending()).toEqual([REKEY_COALESCE_MS]);
    r.reader.close();
    expect(hand.pending()).toEqual([]);
    // A timer that fires anyway re-keys nothing.
    hand.last()();
    r.reader.listsChanged(FILES);
    expect(hand.pending()).toEqual([]);
    await settled();
    expect(rekeys(logs)).toEqual([]);
  });
});

describe("a restart's closure walk with a held import (row 018-86)", SLOW, () => {
  it("re-keys the walked files from the kept export once, not once per file", async () => {
    const first = await refusedForAShortList();
    const { d } = first;
    first.r.reader.close();
    d.stopBeat();
    await d.scheduler.close();
    // No stored list: the restart walks every file.
    for (const file of FILES) d.store.testFiles.remove(file);
    const root = d.root;
    let told: SharedReader | null = null;
    const again = side(root, {
      count: COUNT,
      policy: { ...LOOKUP_ONLY, ...INPUTS },
      onListsChanged: (refs) => told?.listsChanged(refs),
    });
    again.runner.environment = DEV;
    // Each closure answers on a later turn, as a runner's walk does.
    const closure = again.runner.closure;
    again.runner.closure = async (ref) => {
      await sleep(2);
      return closure(ref);
    };
    const logs: string[] = [];
    const r = readerOf(root, {
      store: again.store,
      closure: (ref) => again.scheduler.keyIndex()?.closure(ref)?.paths,
      now: () => again.now(),
      log: (text) => logs.push(text),
    });
    told = r.reader;
    // The reader takes the held import before the walk: no list here yet, nothing re-keyed.
    await r.run();
    expect(rekeys(logs)).toEqual([]);
    await again.scheduler.start();
    await again.quiet();
    await r.reader.idle();
    expect(rekeys(logs)).toHaveLength(1);
    expect(rekeys(logs)[0]).toContain(`re-keyed ${COUNT} of ${COUNT} files`);
    expect(importRekeys(again.store, again.worktreeId).map((row) => row.refused)).toEqual(
      FILES.map(() => null),
    );
  });
});
