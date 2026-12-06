import { setTimeout as sleep } from "node:timers/promises";
import { describe, expect, it } from "vitest";
import type { SyncAnswer } from "../../src/core/types/daemon.js";
import type { InvalidatedPath } from "../../src/core/types/runner.js";
import { SLOW } from "./cleanup.js";
import { ADDED, listed, missed } from "./missed-listing.js";

/*
 * Review 0.1.767 B1 (row 011-493, 011 C4 case 2): a named wait answers after
 * the listing it asked for, also when another wait at the same revision
 * asked first. The first wait's reservation is no listing: a later wait
 * joins it, and the path still costs one touch and one listing per revision.
 */

/** The listing held at a gate: `entered` once it is asked, `release` lets it answer. */
function holdListing(h: Awaited<ReturnType<typeof missed>>["h"]) {
  let enter = () => {};
  const entered = new Promise<void>((resolve) => {
    enter = resolve;
  });
  let release = () => {};
  const gate = new Promise<void>((resolve) => {
    release = resolve;
  });
  const testFiles = h.runner.testFiles.bind(h.runner);
  h.runner.testFiles = async () => {
    enter();
    await gate;
    return testFiles();
  };
  return { entered, release };
}

/** A promise's answer once settled; `undefined` while pending. A rejection is the test's to see. */
function watch(answer: Promise<SyncAnswer>): () => SyncAnswer | undefined {
  let settled: SyncAnswer | undefined;
  answer.then(
    (value) => {
      settled = value;
    },
    () => {},
  );
  return () => settled;
}

describe("review 0.1.767 B1: named waits on one path at one revision", SLOW, () => {
  it("a simultaneous pair and a wait during the listing all answer after it", async () => {
    const { h, lists } = await missed();
    const readers = h.scheduler.readers;
    if (readers === undefined) throw new Error("the scheduler answers no named wait");
    let touches = 0;
    const invalidate = h.runner.invalidate.bind(h.runner);
    h.runner.invalidate = (paths: readonly InvalidatedPath[]) => {
      touches += paths.filter((p) => p.path === ADDED && p.kind === "touch").length;
      return invalidate(paths);
    };
    const { entered, release } = holdListing(h);

    const first = readers.call(h.scheduler, [ADDED], "wait");
    const second = readers.call(h.scheduler, [ADDED], "wait");
    const pair = [watch(first), watch(second)];
    try {
      await entered;
      const during = readers.call(h.scheduler, [ADDED], "wait");
      const all = [...pair, watch(during)];
      await sleep(300);
      expect(all.map((answer) => answer())).toEqual([undefined, undefined, undefined]);

      release();
      const answers = await Promise.all([first, second, during]);
      const revision = answers[0]?.revision;
      for (const answer of answers) {
        expect(answer.revision).toBe(revision);
        expect(answer.readers?.[ADDED]?.map((ref) => ref.path)).toEqual([ADDED]);
      }
      expect({ touches, lists: lists(), listed: listed(h, ADDED) }).toEqual({
        touches: 1,
        lists: 1,
        listed: true,
      });
    } finally {
      release();
    }

    // The attempt is spent: a wait at the same revision joins it and asks nothing more.
    await readers.call(h.scheduler, [ADDED], "wait");
    expect({ touches, lists: lists() }).toEqual({ touches: 1, lists: 1 });
  });
});
