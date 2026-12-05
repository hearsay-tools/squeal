import { describe, expect, it } from "vitest";
import type { LintProvider, LintRunReport } from "../../../src/core/lint/pass/provider.js";
import { project, provider, write } from "./helpers.js";

/*
 * Row 017-41 (gh-140; the human, 2026-12-06: "Finished-first", "Retry
 * once, never turn off", "Both tools"): the ESLint worker's guard is a
 * timer on the daemon's thread. An answer the worker posted before the
 * guard was read keeps its result; a guard timeout gives its files a
 * timed-out `unknown` the pass retries, and never counts toward D9's 3
 * failures in 10 minutes. The stall is `Atomics.wait`: no CPU load.
 */

/** This thread asleep for `ms`, as a daemon whose main thread is held. */
const stall = (ms: number) => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms);

const OK = { path: "src/ok.js", text: "export const ok = 1;\n" };
const UNUSED = { path: "src/unused.js", text: "const unused = 1;\n" };
const BLOCK = { path: "src/bad.js", text: "// HAZARD_BLOCK\nexport const bad = 1;\n" };
const EXIT = { path: "src/bad.js", text: "// HAZARD_EXIT\nexport const bad = 1;\n" };

async function opened(options: Parameters<typeof provider>[1] = {}): Promise<LintProvider> {
  const eslint = provider(project("hazard"), options);
  expect(await eslint.open()).toHaveProperty("tool", "eslint");
  expect(await eslint.refresh("none")).toHaveProperty("closure");
  return eslint;
}

describe("the ESLint worker's guard across a stalled thread (row 017-41)", () => {
  it("an answer posted while the thread slept past the guard keeps its pass and its finding", async () => {
    const eslint = await opened({ guardMs: 500, now: () => 0 });
    for (const _ of [1, 2, 3, 4]) {
      const report = eslint.lint([OK, UNUSED]);
      // The call is posted once its microtasks ran; the worker answers while this thread sleeps.
      await new Promise((resolve) => setImmediate(resolve));
      stall(3_000);
      const { results } = (await report) as LintRunReport;
      expect(results.get(OK.path)).toEqual({ findings: [] });
      expect(results.get(UNUSED.path)).toMatchObject({
        findings: [{ rule: "no-unused-vars", line: 1 }],
      });
    }
  }, 60_000);

  it("a worker that really blocks still times out; any number of timeouts never turns ESLint off", async () => {
    const eslint = await opened({ guardMs: 500, now: () => 0 });
    for (const _ of [1, 2, 3, 4]) {
      const { results } = (await eslint.lint([BLOCK])) as LintRunReport;
      expect(results.get(BLOCK.path)).toEqual({ unknown: "timed out after 0.5 s", timedOut: true });
    }
    const next = (await eslint.lint([OK])) as LintRunReport;
    expect(next.results.get(OK.path)).toEqual({ findings: [] });
  }, 60_000);

  it("timeouts do not count beside crashes: the third crash still turns it off", async () => {
    const eslint = await opened({ guardMs: 500, now: () => 0 });
    for (const bad of [EXIT, BLOCK, EXIT, BLOCK]) {
      expect(await eslint.lint([bad])).toHaveProperty("results");
    }
    expect(await eslint.lint([EXIT])).toEqual({
      off: "the ESLint worker failed 3 times; the ESLint worker exited with code 3",
    });
  }, 60_000);

  it("an `inputs` answer posted while the thread slept past the guard is kept", async () => {
    const eslint = await opened({ guardMs: 500, now: () => 0 });
    const report = eslint.inputs([OK.path]);
    await new Promise((resolve) => setImmediate(resolve));
    stall(2_000);
    expect([...(await report).keys()]).toEqual([OK.path]);
  }, 60_000);

  it("a config whose load hangs rejects each open as a timeout (for the pass's retry) and never turns ESLint off", async () => {
    const root = project("hazard");
    write(
      root,
      "eslint.config.js",
      `${"Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 20000);"}\nexport default [];\n`,
    );
    const eslint = provider(root, { loadGuardMs: 500, now: () => 0 });
    for (const _ of [1, 2, 3, 4]) {
      const error = await eslint.open().then(
        () => null,
        (e: unknown) => e,
      );
      expect(error).toMatchObject({
        message: expect.stringMatching(/^timed out after 0.5 s/),
        timedOut: true,
      });
    }
  }, 60_000);
});
