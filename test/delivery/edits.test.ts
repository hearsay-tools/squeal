import { beforeEach, describe, expect, it, vi } from "vitest";
import { createDelivery } from "../../src/core/delivery/delivery.js";
import { editsMetaKey } from "../../src/core/delivery/edits.js";
import { drop } from "../../src/core/delivery/expiry.js";
import { formatDelta } from "../../src/core/delivery/format.js";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import { recordRefinedApplied } from "../../src/core/scheduler/refined.js";
import { readRekeyed, recordRekeyed } from "../../src/core/scheduler/rekeyed-record.js";
import { createStateSink } from "../../src/core/state/sink.js";
import type { Consumer, HarnessDelivery } from "../../src/core/types/delivery.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { StateSink } from "../../src/core/types/state.js";
import type { Store } from "../../src/core/types/store.js";
import { CONSUMER_EXPIRY_MS, type TestFileKeyRecord } from "../../src/core/types/store-records.js";
import { check, FILE, freshStore, result, WT } from "../state/helpers.js";
import { fixedStatus, liveDaemon } from "./fakes.js";

/*
 * Task 001-224 (spec 005 D6, proposal c): the first delivery after a
 * consumer's first edit says Squeal saw it and how many test files it
 * queued, once. Row 005-93 (c), replacing 001-223's settled line: a news
 * header counts the test files the consumer's edits affect; once every one
 * has run, it says so, and edits count again from that revision.
 */

const C1: Consumer = { worktreeId: WT, sessionId: "s1", agentId: "main" };
const OTHER: Consumer = { worktreeId: WT, sessionId: "s3", agentId: "main" };
const OTHER_FILE: TestFileRef = { project: "", path: "src/b.test.ts" };
const BACKLOG: TestFileRef = { project: "", path: "src/c.test.ts" };
const NEVER_RUN: TestFileRef = { project: "", path: "src/d.test.ts" };
const A = check("a");
const B = check("b", OTHER_FILE);
const NONE = { checkpointId: null };
const SAW = /Squeal saw your edit and queued (\d+) test files?; results arrive/;
const ALL_RAN = /your edits affect (?:has run|have all run)\./;
const NOT_RUN = /your edits affect (?:has|have) not run\./;

let store: Store;
let sink: StateSink;
let delivery: HarnessDelivery;
let revision: number;

beforeEach(() => {
  store = freshStore();
  sink = createStateSink(store);
  delivery = createDelivery(store, { status: fixedStatus() });
  revision = 0;
  liveDaemon(store, WT);
  key(FILE, "k1");
  key(OTHER_FILE, "b1");
  key(BACKLOG, "c1", "queued");
  sink.applyResults(WT, 0, [result(A, "pass"), result(B, "pass", { key: "b1" })], NONE);
});

/** `file`'s row as the scheduler writes it at the current revision. */
function key(file: TestFileRef, k: string, pending: TestFileKeyRecord["pending"] = null): void {
  store.testFileKeys.upsertMany([{ worktreeId: WT, testFile: file, key: k, revision, pending }]);
}

/**
 * The scheduler's record that the current revision's change re-keyed `file`
 * (`recordRekeyed`): `open` stays the earliest revision with no result.
 */
function moved(file: TestFileRef, open = revision): void {
  recordRekeyed(store, WT, [{ id: testFileId(file), open, moved: revision }], []);
}

/** The scheduler's record that `file` has its result, or `unknown`, at its key. */
function resolved(file: TestFileRef): void {
  recordRekeyed(store, WT, [{ id: testFileId(file), open: null, moved: null }], []);
}

/** A watched revision changing `paths`; the runner part is applied unless `refinedTo` says. */
function edit(paths: readonly string[], refinedTo = Number.NaN): void {
  revision = store.revisions.append({
    worktreeId: WT,
    // Row 005-97: now, so no result here reads as late (`test/delivery/late.test.ts` tests late).
    createdAt: Date.now(),
    head: null,
    dirty: true,
    trigger: "watch",
    changes: paths.map((path) => ({ path, oldHash: null, newHash: `h-${path}-${revision}` })),
  }).number;
  recordRefinedApplied(store, WT, Number.isNaN(refinedTo) ? revision : refinedTo);
}

/** The consumer's edit of `src/a.ts` re-keys `FILE` and queues it. */
function editA(): void {
  edit(["src/a.ts"]);
  key(FILE, `k${revision + 1}`, "queued");
  moved(FILE);
}

/** `FILE`'s result at its current key lands. */
function finishA(): void {
  key(FILE, `k${revision + 1}`);
  sink.applyResults(WT, revision, [result(A, "pass", { key: `k${revision + 1}` })], NONE);
  resolved(FILE);
}

/** Another check fails anew at its unchanged key: news that delivers anyway. */
function otherNews(message: string): void {
  sink.applyResults(WT, revision, [result(B, "fail", { key: "b1", message })], NONE);
}

async function text(stop = false): Promise<string | null> {
  const delta = await delivery.onToolBoundary(C1, { stop });
  return delta === null ? null : formatDelta(delta);
}

describe("the first delivery after the consumer's first edit (task 001-224)", () => {
  it("says once that Squeal saw it and how many test files it queued", async () => {
    await delivery.register(C1);
    editA();
    const said = await text();
    // Row 011-262: a change delivery's header names the changed paths, as the full form does.
    // Row 005-91 (c): the title names the line. Row 005-141: the saw-edit line counts the file
    // not run, so the header leaves its own count out.
    expect(said).toMatch(
      /^SQUEAL · your edit queued 1 test file at revision 1\nRevision 1 \(changed src\/a\.ts\)\.\n/,
    );
    expect(said).not.toMatch(NOT_RUN);
    expect(said).toContain(
      "Squeal saw your edit and queued 1 test file; results arrive with later tool calls, and passes stay silent unless they follow a failure.",
    );
    expect(await text()).toBeNull();
    editA();
    otherNews("b2");
    expect(await text()).not.toMatch(SAW);
  });

  it("says nothing to a consumer that never edits", async () => {
    await delivery.register(C1);
    expect(await text()).toBeNull();
    otherNews("b2");
    expect(await text()).not.toMatch(SAW);
  });

  it("counts only the files whose key the edits moved, not a backlog file queued before", async () => {
    await delivery.register(C1);
    edit(["src/a.ts", "src/b.ts"]);
    key(FILE, "k9", "queued");
    key(OTHER_FILE, "b9", "running");
    key(BACKLOG, "c1", "running");
    moved(FILE);
    moved(OTHER_FILE);
    expect((await text())?.match(SAW)?.[1]).toBe("2");
  });

  it("counts a test file the consumer added, not one first listed", async () => {
    await delivery.register(C1);
    edit(["src/new.test.ts"]);
    key({ project: "", path: "src/new.test.ts" }, "n1", "queued");
    key({ project: "", path: "src/listed.test.ts" }, "l1", "queued");
    moved({ project: "", path: "src/new.test.ts" });
    expect((await text())?.match(SAW)?.[1]).toBe("1");
  });

  it("counts a file first listed after registration once a source edit re-keys it (review wave 13u, B1)", async () => {
    const listed: TestFileRef = { project: "", path: "src/listed.test.ts" };
    await delivery.register(C1);
    key(listed, "l0", "queued");
    edit(["src/listed.ts"]);
    key(listed, "l1", "queued");
    moved(listed);
    expect((await text())?.match(SAW)?.[1]).toBe("1");
  });

  it("waits for an edit that queues a test file", async () => {
    await delivery.register(C1);
    edit(["README.md"]);
    expect(await text()).toBeNull();
    editA();
    expect((await text())?.match(SAW)?.[1]).toBe("1");
  });

  it("waits for the runner part of the edit's revision", async () => {
    await delivery.register(C1);
    edit(["src/a.ts"], 0);
    expect(await text()).toBeNull();
    recordRefinedApplied(store, WT, revision);
    key(FILE, "k9", "queued");
    moved(FILE);
    expect(await text()).toMatch(SAW);
  });

  it("never delivers on its own at a Stop, and rides on a Stop's other news", async () => {
    await delivery.register(C1);
    editA();
    expect(await text(true)).toBeNull();
    otherNews("b2");
    expect(await text(true)).toMatch(SAW);
    expect(await text()).toBeNull();
  });

  it("is said when the turn starts, as at a tool boundary", async () => {
    await delivery.register(C1);
    editA();
    const delta = await delivery.startTurn(C1);
    expect(delta?.sawEdit).toEqual({ queued: 1 });
  });
});

describe("the own count in a news header (row 005-93 c, replacing 001-223)", () => {
  async function sawEdit(): Promise<void> {
    await delivery.register(C1);
    editA();
    expect(await text()).toMatch(SAW);
  }

  it("counts a file the edits affect as not run while it is pending", async () => {
    await sawEdit();
    otherNews("b2");
    const said = await text();
    expect(said).toContain(
      "Revision 1 (changed src/a.ts): the 1 test file your edits affect has not run.",
    );
    expect(said).not.toMatch(ALL_RAN);
  });

  it("says once every one has run, on the next delivery with news, and then counts from there", async () => {
    await sawEdit();
    finishA();
    expect(await text()).toBeNull();
    otherNews("b2");
    expect(await text()).toContain(": the 1 test file your edits affect has run.");
    otherNews("b3");
    const next = await text();
    expect(next).toContain("Revision 1 (changed src/a.ts).");
    expect(next).not.toMatch(/your edits affect/);
  });

  it("is held by a file the edits re-keyed and moved back before its result (review wave 13u, B1)", async () => {
    key(NEVER_RUN, "d0", "queued");
    await delivery.register(C1);
    edit(["src/a.ts", "src/d.ts"]);
    key(FILE, `k${revision + 1}`, "queued");
    key(NEVER_RUN, "d1", "queued");
    moved(FILE);
    moved(NEVER_RUN);
    expect((await text())?.match(SAW)?.[1]).toBe("2");
    const first = revision;
    edit(["src/d.ts"]);
    key(NEVER_RUN, "d0", "queued");
    moved(NEVER_RUN, first);
    finishA();
    otherNews("b2");
    // Row 005-162: FILE was re-keyed at the first edit, not the latest, so the count names its span.
    const span = "your edits since this session began affect";
    expect(await text()).toContain(`1 of the 2 test files ${span} has not run.`);
    key(NEVER_RUN, "d0");
    resolved(NEVER_RUN);
    otherNews("b3");
    expect(await text()).toContain(`the 2 test files ${span} have all run.`);
  });

  it("is not held by a backlog file whose key the edits did not move", async () => {
    await sawEdit();
    key(BACKLOG, "c1", "running");
    finishA();
    otherNews("b2");
    expect(await text()).toMatch(ALL_RAN);
  });

  it("counts later edits from the revision it said all had run", async () => {
    await sawEdit();
    finishA();
    otherNews("b2");
    expect(await text()).toMatch(ALL_RAN);
    editA();
    otherNews("b3");
    expect(await text()).toMatch(NOT_RUN);
    finishA();
    otherNews("b4");
    expect(await text()).toContain("the 1 test file your edits affect has run.");
  });

  it("says only that a pass stays silent when the first edit's files already ran", async () => {
    await delivery.register(C1);
    edit(["src/a.ts"]);
    moved(FILE);
    finishA();
    const said = await text();
    expect(said).toContain("the 1 test file your edits affect has run.");
    expect(said).toContain(
      "Squeal saw your edit; passes stay silent unless they follow a failure.",
    );
    expect(said).not.toMatch(SAW);
    otherNews("b2");
    expect(await text()).not.toMatch(/Squeal saw your edit|re-keyed|your edits affect/);
  });
});

describe("the consumer's edit state", () => {
  const ALSO: Consumer = { ...C1, sessionId: "s2" };
  const FIRST_LINE = /Squeal saw your edit and queued/;

  async function saidOnce(): Promise<void> {
    await delivery.register(C1);
    editA();
    expect(await text()).toMatch(FIRST_LINE);
  }

  /** The next edit's delivery, with other news so it delivers either way. */
  async function nextEdit(consumer: Consumer = C1): Promise<string | null> {
    editA();
    otherNews(`b${revision}`);
    const delta = await delivery.onToolBoundary(consumer);
    return delta === null ? null : formatDelta(delta);
  }

  it("is written once per registration and per said line, never per quiet delivery", async () => {
    const set = vi.spyOn(store.meta, "set");
    const writes = () => set.mock.calls.filter(([k]) => k === editsMetaKey(WT)).length;
    await delivery.register(C1);
    expect(writes()).toBe(1);
    editA();
    await text();
    expect(writes()).toBe(2);
    otherNews("b2");
    await text();
    expect(writes()).toBe(2);
    await delivery.register(C1);
    expect(writes()).toBe(2);
  });

  it("keeps no key snapshot", async () => {
    await saidOnce();
    expect(Object.keys(JSON.parse(store.meta.get(editsMetaKey(WT)) ?? "{}"))).toHaveLength(1);
    expect(store.meta.get(`edit-keys:${JSON.stringify([WT, "s1", "main"])}`)).toBeNull();
  });

  it("keeps the first edit's line said across unregister and resume (review wave 13u, B2)", async () => {
    await saidOnce();
    await delivery.unregister(C1);
    expect(store.meta.get(editsMetaKey(WT))).toBe("{}");
    await delivery.register(C1);
    expect(await nextEdit()).not.toMatch(FIRST_LINE);
  });

  it("keeps it across a waiterless expiry and resume within the parked lifetime (B2)", async () => {
    await saidOnce();
    store.transaction(() => drop(store, C1, Date.now()));
    expect(store.consumers.get(C1)).toBeNull();
    await delivery.register(C1);
    expect(await nextEdit()).not.toMatch(FIRST_LINE);
  });

  it("says it again once the parked registration is past its lifetime (B2)", async () => {
    let now = 1_000;
    delivery = createDelivery(store, { status: fixedStatus(), now: () => now });
    await saidOnce();
    await delivery.unregister(C1);
    now += CONSUMER_EXPIRY_MS + 1;
    await delivery.register(C1);
    expect(await nextEdit()).toMatch(FIRST_LINE);
  });

  it("gives a new session its own line (B2)", async () => {
    await saidOnce();
    await delivery.unregister(C1);
    await delivery.register(ALSO);
    expect(await nextEdit(ALSO)).toMatch(FIRST_LINE);
  });
});

describe("the scheduler's re-key record, as delivery prunes it", () => {
  it("drops resolved entries every consumer's edits are past, and keeps open ones", async () => {
    await delivery.register(C1);
    editA();
    key(NEVER_RUN, "d1", "queued");
    moved(NEVER_RUN);
    await text();
    finishA();
    key(NEVER_RUN, "d1");
    resolved(NEVER_RUN);
    otherNews("b2");
    expect(await text()).toMatch(ALL_RAN);
    expect(readRekeyed(store, WT).size).toBe(0);
    editA();
    await delivery.unregister(C1);
    expect([...readRekeyed(store, WT).keys()]).toEqual([testFileId(FILE)]);
  });

  it("keeps a resolved entry another consumer's edits have not settled", async () => {
    await delivery.register(C1);
    await delivery.register(OTHER);
    editA();
    finishA();
    expect(await text()).toMatch(/Squeal saw your edit;/);
    expect([...readRekeyed(store, WT).keys()]).toEqual([testFileId(FILE)]);
    // Row 005-100: parked, OTHER may resume with its count, so the entry stays.
    await delivery.unregister(OTHER);
    expect([...readRekeyed(store, WT).keys()]).toEqual([testFileId(FILE)]);
  });

  it("drops it once no registered or parked consumer's count reads it", async () => {
    let now = 1_000;
    delivery = createDelivery(store, { status: fixedStatus(), now: () => now });
    await delivery.register(C1);
    await delivery.register(OTHER);
    editA();
    finishA();
    expect(await text()).toMatch(/Squeal saw your edit;/);
    await delivery.unregister(OTHER);
    now += CONSUMER_EXPIRY_MS + 1;
    // C1 leaves after OTHER's parked registration expired: no count reads the entry.
    await delivery.unregister(C1);
    await delivery.register(C1);
    await delivery.unregister(C1);
    expect(readRekeyed(store, WT).size).toBe(0);
  });
});

describe("the own count is acknowledged only where it is shown (review 0.1.534 B1)", () => {
  it("a Stop's full header leaves the count for the next news, which says it once", async () => {
    await delivery.register(C1);
    editA();
    // Row 005-141: the saw-edit line carries the count of the files not run.
    expect(await text()).toMatch(SAW);
    finishA();
    otherNews("b2");
    // Stop renders the full header (`src/harness/shared/stop.ts`), which shows no own count.
    const stopped = await delivery.onToolBoundary(C1, { stop: true });
    expect(stopped).not.toBeNull();
    if (stopped === null) return;
    expect(formatDelta(stopped, "squeal", undefined, "full")).not.toMatch(ALL_RAN);
    expect(readRekeyed(store, WT).size).toBe(1);
    otherNews("b3");
    expect(await text()).toMatch(ALL_RAN);
    expect(readRekeyed(store, WT).size).toBe(0);
    otherNews("b4");
    expect(await text()).not.toMatch(ALL_RAN);
  });
});

describe("a peek's news header counts the consumer's own files (review 0.1.534 B2)", () => {
  const peeked = async () => {
    const delta = await delivery.peek(C1, { kinds: ["pass-to-fail", "first-seen-fail"] });
    return delta === null ? null : formatDelta(delta);
  };

  it("says a file of an earlier edit has not run, with no first-edit line", async () => {
    await delivery.register(C1);
    editA();
    otherNews("b2");
    const said = await peeked();
    expect(said).toMatch(NOT_RUN);
    expect(said).not.toMatch(SAW);
    // The first-edit line is not spent by a peek: the next boundary still says it.
    otherNews("b3");
    expect(await text()).toMatch(SAW);
  });

  it("says all have run once the file finished, and resets the count once", async () => {
    await delivery.register(C1);
    editA();
    await text();
    finishA();
    otherNews("b2");
    expect(await peeked()).toMatch(ALL_RAN);
    otherNews("b3");
    expect(await text()).not.toMatch(ALL_RAN);
  });

  it("gives no count to a consumer with no edit", async () => {
    await delivery.register(C1);
    otherNews("b2");
    const said = await peeked();
    expect(said).not.toMatch(ALL_RAN);
    expect(said).not.toMatch(NOT_RUN);
  });
});
