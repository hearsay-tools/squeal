import { setTimeout as sleep } from "node:timers/promises";
import { describe, expect, it } from "vitest";
import { publish, readerOf, scratch } from "./reader-kit.js";
import { cloneOf, cloneWith } from "./remote.js";

/*
 * Spec 026 D29.1 (row 026-68): the reader's first pass waits for what the
 * daemon gives it (the dormant listing's settling), so the import keys into
 * the environments the listing recorded. Without the option it starts at
 * once, and the reader's stop ends the wait with no git started.
 */

/** A promise and its resolve. */
function gate(): { readonly wait: Promise<void>; readonly open: () => void } {
  let open = () => {};
  const wait = new Promise<void>((resolve) => {
    open = resolve;
  });
  return { wait, open };
}

async function published() {
  const s = scratch();
  const ci = cloneWith(s, "ci", 1);
  const [c0] = ci.commits as [string];
  await publish(ci.root, c0);
  return { dev: cloneOf(s, "dev"), commit: c0 };
}

describe("the reader's first pass after the listing settled (026 D29.1)", () => {
  it("imports nothing until the wait resolves, then imports at once", async () => {
    const { dev, commit } = await published();
    const first = gate();
    const { reader, commits, imported } = readerOf(dev, { firstPassAfter: first.wait });
    reader.nudge();
    await sleep(300);
    expect(commits(), "no import while the listing runs").toEqual([]);
    first.open();
    await reader.idle();
    expect(commits()).toEqual([commit]);
    expect(imported()).toBe(1);
  });

  it("a nudge meanwhile adds no second pass, and a rejected wait still imports", async () => {
    const { dev, commit } = await published();
    const { reader, commits, imported } = readerOf(dev, {
      firstPassAfter: Promise.reject(new Error("listing failed")),
    });
    reader.nudge();
    reader.nudge();
    await reader.idle();
    expect(commits()).toEqual([commit]);
    expect(imported()).toBe(1);
  });

  it("with no wait the first pass starts as before", async () => {
    const { dev, commit } = await published();
    const { run, commits } = readerOf(dev);
    await run();
    expect(commits()).toEqual([commit]);
  });

  it("the stop ends the wait and no pass runs", async () => {
    const { dev } = await published();
    const first = gate();
    const { reader, commits, imported } = readerOf(dev, { firstPassAfter: first.wait });
    reader.nudge();
    reader.close();
    await reader.idle();
    first.open();
    await sleep(100);
    expect(commits()).toEqual([]);
    expect(imported()).toBe(0);
  });
});
