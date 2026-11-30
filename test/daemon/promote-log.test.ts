import { describe, expect, it, onTestFinished } from "vitest";
import { requestDaemon } from "../../src/core/daemon/client.js";
import { startDaemon } from "../../src/core/daemon/daemon.js";
import { createFixtureRepo, SLOW } from "./helpers.js";

/*
 * Row 011-445 (gh-338): the daemon logs each promotion it takes, with how
 * many files it moves up, how many the wait's paths select, and whether the
 * cap cut the list (and so catch-up was woken); a promotion from an older
 * CLI, with no count, says the count is unknown.
 */

describe("the daemon logs each promotion (011-445)", () => {
  it("names the file count, the selected count and whether it was capped", SLOW, async () => {
    const repo = createFixtureRepo();
    onTestFinished(repo.cleanup);
    const lines: string[] = [];
    const daemon = await startDaemon({ root: repo.root, env: repo.env, log: (l) => lines.push(l) });
    if ("reason" in daemon) throw new Error(daemon.message);
    onTestFinished(async () => {
      await daemon.stop("stop-requested");
    });
    await daemon.ready;
    const Z = { project: "", path: "test/z.test.ts" };

    const capped = {
      type: "promote",
      testFiles: [Z],
      withinMs: 30_000,
      wakeCatchUp: true,
      selected: 512,
    } as const;
    await requestDaemon(daemon.socketPath, capped, 5_000);
    await requestDaemon(
      daemon.socketPath,
      { type: "promote", testFiles: [Z], withinMs: 9_600 },
      5_000,
    );

    const promotions = () => lines.filter((l) => l.startsWith("promotion:"));
    await expect
      .poll(promotions)
      .toEqual([
        "promotion: 1 test file for 30 s, 512 selected, capped: yes, catch-up woken: yes",
        "promotion: 1 test file for 10 s, selected unknown, capped: no, catch-up woken: no",
      ]);
  });
});
