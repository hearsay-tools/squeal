import { describe, expect, it } from "vitest";
import type { RecoveringRunner } from "../../src/core/daemon/runner.js";
import { openedAtStart } from "../../src/core/daemon/runner-assembly/opens.js";
import { SOURCE_LAUNCH } from "../runner-host/process-helpers.js";

/*
 * Spec 021 D20.1 (row 021-26): a local runner host (the fast Vitest
 * instance, each node:test and pytest runner) starts on the first call that
 * needs it, not at daemon start. Runners in this process still open there.
 */

describe("the daemon's start (spec 021 D20.1)", () => {
  /** A runner whose `open` is counted in `opened`. */
  const counted = (name: string, opened: string[]) =>
    ({
      open: async () => {
        opened.push(name);
        return true;
      },
    }) as unknown as RecoveringRunner;

  it("opens no runner in a local runner host: each starts on its first call", async () => {
    const opened: string[] = [];
    const sets = [
      { members: () => [counted("node-test", opened)] },
      { members: () => [counted("pytest", opened)] },
    ];
    const host = { launch: SOURCE_LAUNCH, version: "0.0.0-test" };
    // A hosted Vitest is passed as `null`.
    await Promise.all(await openedAtStart(async () => false, null, host, sets));
    expect(opened).toEqual([]);
    await Promise.all(
      await openedAtStart(async () => false, counted("vitest", opened), undefined, sets),
    );
    expect(opened).toEqual(["vitest", "node-test", "pytest"]);
  });

  it("keeps Vitest closed while dependencies await install, and still opens listed runners", async () => {
    const opened: string[] = [];
    const sets = [
      { members: () => [counted("node-test", opened)] },
      { members: () => [counted("pytest", opened)] },
    ];
    await Promise.all(
      await openedAtStart(async () => true, counted("vitest", opened), undefined, sets),
    );
    // CORNER: task 001-113's install guard covers Vitest only; unhosted listed runners still open at start.
    expect(opened).toEqual(["node-test", "pytest"]);
  });

  it("does not read the install state when Vitest is deferred", async () => {
    const opened: string[] = [];
    let installChecks = 0;
    const sets = [
      { members: () => [counted("node-test", opened)] },
      { members: () => [counted("pytest", opened)] },
    ];
    await Promise.all(
      await openedAtStart(
        async () => {
          installChecks += 1;
          return false;
        },
        counted("vitest", opened),
        undefined,
        sets,
        true,
      ),
    );
    expect(installChecks).toBe(0);
    expect(opened).toEqual(["node-test", "pytest"]);
  });

  it("does not read the install state when Vitest is null with no host", async () => {
    const opened: string[] = [];
    let installChecks = 0;
    const sets = [
      { members: () => [counted("node-test", opened)] },
      { members: () => [counted("pytest", opened)] },
    ];
    await Promise.all(
      await openedAtStart(
        async () => {
          installChecks += 1;
          return false;
        },
        null,
        undefined,
        sets,
      ),
    );
    expect(installChecks).toBe(0);
    expect(opened).toEqual(["node-test", "pytest"]);
  });
});
