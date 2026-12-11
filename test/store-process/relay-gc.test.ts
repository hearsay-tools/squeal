import { runInNewContext } from "node:vm";
import { describe, expect, it } from "vitest";
import { lendGc, ThreadGc } from "../../src/core/store-process/relay-gc.js";

/*
 * Spec 025 D17 (row 025-54): the main thread lends the relay thread `gc`
 * by holding `--expose-gc` on while it waits for the thread to take it,
 * and never leaves the flag on for a context made after (row 011-69).
 */

const gcSeen = () => runInNewContext("typeof gc") as string;

describe("lending gc to the relay thread (row 025-54)", () => {
  it("is taken by a thread that answers, which then collects; the flag is off after", () => {
    const thread = new ThreadGc();
    expect(thread.collect()).toBeNull();

    expect(lendGc((signal) => thread.answer(signal), 200)).toBe("found");

    expect(gcSeen()).toBe("undefined");
    expect(thread.collect()).toMatch(
      /^the code-store relay thread's last-resort GC took its heap in use from \d+ to \d+ MiB, and the daemon's (private memory|RSS) from \d+ to \d+ MiB, in a \d+ ms pause$/,
    );
    // Taken for good: a later lend answers at once, with no new lookup needed.
    expect(lendGc((signal) => thread.answer(signal), 200)).toBe("found");
  });

  it("misses a thread that does not answer in time, which then takes nothing from that lend", () => {
    let late: Int32Array | null = null;
    const started = performance.now();

    expect(
      lendGc((signal) => {
        late = signal;
      }, 50),
    ).toBe("missed");

    expect(performance.now() - started).toBeLessThan(1_000);
    expect(gcSeen()).toBe("undefined");
    const thread = new ThreadGc();
    if (late !== null) thread.answer(late);
    expect(thread.collect()).toBeNull();
    // The next lend reaches it.
    expect(lendGc((signal) => thread.answer(signal), 200)).toBe("found");
    expect(thread.collect()).not.toBeNull();
  });
});
