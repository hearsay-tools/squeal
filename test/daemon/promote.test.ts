import { mkdtempSync, rmSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, describe, expect, it } from "vitest";
import { requestDaemon } from "../../src/core/daemon/client.js";
import { prepareFrontDesk } from "../../src/core/daemon/desk.js";
import { createHandlers, type HandlerContext } from "../../src/core/daemon/handlers.js";
import { promotionLogLine } from "../../src/core/daemon/promotion-log.js";
import { parseRequest } from "../../src/core/daemon/protocol.js";
import type { AbsolutePath } from "../../src/core/types/common.js";
import type { TestFileRef } from "../../src/core/types/keys.js";

/*
 * Spec 011 C15 (task 011-11): a named wait sends `promote` with the test
 * files its paths select by themselves and what is left of the wait. The
 * daemon answers at once and hands them to the scheduler; one without it
 * answers an error, and the wait reads only.
 */

const cleanups: (() => unknown)[] = [];
afterEach(async () => {
  for (const cleanup of cleanups.splice(0).reverse()) await cleanup();
});

const Z: TestFileRef = { project: "", path: "test/z.test.ts" };

function handler(requestPromotion: NonNullable<HandlerContext["requestPromotion"]> | null) {
  return createHandlers({
    worktreeId: "0123456789abcdef" as never,
    root: "/" as never,
    squealVersion: "0.0.0-test",
    startedAt: 1 as never,
    token: "t",
    phase: () => "ready",
    requestFullSuite: () => new Promise(() => {}),
    ...(requestPromotion === null ? {} : { requestPromotion }),
    onActivity: () => {},
    onStop: () => {},
    onStepDown: () => {},
  });
}

describe("the promote request (spec 011 C15)", () => {
  it("parses the test files and the time left, and refuses anything else", () => {
    const line = JSON.stringify({ type: "promote", testFiles: [{ ...Z, extra: 1 }], withinMs: 5 });
    expect(parseRequest(line)).toEqual({ type: "promote", testFiles: [Z], withinMs: 5 });
    expect(parseRequest('{"type":"promote","testFiles":[{"path":"a"}],"withinMs":5}')).toBe(
      '"testFiles" must be a list of { project, path } strings',
    );
    expect(parseRequest('{"type":"promote","testFiles":[],"withinMs":-1}')).toBe(
      '"withinMs" must be a number of milliseconds',
    );
    expect(parseRequest('{"type":"promote","testFiles":[]}')).toBe(
      '"withinMs" must be a number of milliseconds',
    );
  });

  it("row 024-01: keeps `wakeCatchUp` only when true, and refuses a non-boolean", () => {
    const line = (wake: unknown) =>
      JSON.stringify({ type: "promote", testFiles: [Z], withinMs: 5, wakeCatchUp: wake });
    expect(parseRequest(line(true))).toEqual({
      type: "promote",
      testFiles: [Z],
      withinMs: 5,
      wakeCatchUp: true,
    });
    expect(parseRequest(line(false))).toEqual({ type: "promote", testFiles: [Z], withinMs: 5 });
    expect(parseRequest(line("yes"))).toBe('"wakeCatchUp" must be a boolean');
  });

  it("row 011-445: keeps `selected` when sent, absent when not, and refuses a non-count", () => {
    const line = (extra: object) =>
      JSON.stringify({ type: "promote", testFiles: [Z], withinMs: 5, ...extra });
    expect(parseRequest(line({ wakeCatchUp: true, selected: 512 }))).toEqual({
      type: "promote",
      testFiles: [Z],
      withinMs: 5,
      wakeCatchUp: true,
      selected: 512,
    });
    // An older CLI sends no count.
    expect(parseRequest(line({}))).toEqual({ type: "promote", testFiles: [Z], withinMs: 5 });
    expect(parseRequest(line({ selected: 1.5 }))).toBe('"selected" must be a count of test files');
    expect(parseRequest(line({ selected: "9" }))).toBe('"selected" must be a count of test files');
  });

  it("row 011-445: hands `selected` on, undefined from an older CLI", () => {
    const counts: (number | undefined)[] = [];
    const handle = handler((_files, _withinMs, _wake, selected) => {
      counts.push(selected);
      return new Promise(() => {});
    });
    handle({ type: "promote", testFiles: [Z], withinMs: 1, wakeCatchUp: true, selected: 60 });
    handle({ type: "promote", testFiles: [Z], withinMs: 1 });
    expect(counts).toEqual([60, undefined]);
  });

  it("row 011-445: the daemon's log line names the count, whether capped, and the wake", () => {
    expect(promotionLogLine(31, 118_400, true, 512)).toBe(
      "promotion: 31 test files for 118 s, 512 selected, capped: yes, catch-up woken: yes",
    );
    expect(promotionLogLine(1, 60_000, false, 1)).toBe(
      "promotion: 1 test file for 60 s, 1 selected, capped: no, catch-up woken: no",
    );
    expect(promotionLogLine(0, 5_000, false, undefined)).toBe(
      "promotion: 0 test files for 5 s, selected unknown, capped: no, catch-up woken: no",
    );
  });

  it("row 024-01: hands `wakeCatchUp` to the scheduler", () => {
    const wakes: (true | undefined)[] = [];
    const handle = handler((_files, _withinMs, wake) => {
      wakes.push(wake);
      return new Promise(() => {});
    });
    handle({ type: "promote", testFiles: [], withinMs: 1, wakeCatchUp: true });
    handle({ type: "promote", testFiles: [Z], withinMs: 1 });
    expect(wakes).toEqual([true, undefined]);
  });

  it("answers at once and hands the files to the scheduler", () => {
    const calls: [readonly TestFileRef[], number][] = [];
    const handle = handler((files, withinMs) => {
      calls.push([files, withinMs]);
      return new Promise(() => {});
    });
    expect(handle({ type: "promote", testFiles: [Z], withinMs: 60_000 })).toMatchObject({
      ok: true,
      type: "promote",
    });
    expect(calls).toEqual([[[Z], 60_000]]);
  });

  it("refuses on a daemon that cannot promote", () => {
    expect(handler(null)({ type: "promote", testFiles: [Z], withinMs: 1 })).toMatchObject({
      ok: false,
      error: "this daemon cannot promote",
    });
  });
});

describe("promote through the front desk", () => {
  it.each([
    { name: "in the worker thread", worker: true },
    { name: "on the main thread", worker: false },
  ])("reaches the daemon's requestPromotion $name", async ({ worker }) => {
    const dir = mkdtempSync("/tmp/sq-promote-");
    cleanups.push(() => rmSync(dir, { recursive: true, force: true }));
    const socketPath = join(dir, "d.sock") as AbsolutePath;
    const calls: [readonly TestFileRef[], number][] = [];
    const wakes: (true | undefined)[] = [];
    const counts: (number | undefined)[] = [];
    const prepared = prepareFrontDesk(
      worker
        ? {
            script: fileURLToPath(new URL("../../src/core/daemon/front-desk.ts", import.meta.url)),
            execArgv: [
              "--disable-warning=ExperimentalWarning",
              "--import",
              fileURLToPath(new URL("../store/child/register-ts.mjs", import.meta.url)),
            ],
          }
        : null,
    );
    const desk = await prepared.open(
      {
        socketPath,
        worktreeId: "0123456789abcdef" as never,
        root: "/",
        squealVersion: "0.0.0-test",
        startedAt: 1 as never,
        token: "t",
      },
      {
        onActivity: () => {},
        requestFullSuite: () => new Promise(() => {}),
        requestSlowSuite: () => new Promise(() => {}),
        requestSync: () => new Promise(() => {}),
        requestPromotion: async (files, withinMs, wake, selected) => {
          calls.push([files, withinMs]);
          wakes.push(wake);
          counts.push(selected);
        },
        onStop: () => {},
        onStepDown: () => {},
        onFailure: () => {},
      },
    );
    cleanups.push(() => desk.close());
    desk.setPhase("ready");

    const request = { type: "promote", testFiles: [Z], withinMs: 30_000 } as const;
    expect(await requestDaemon(socketPath, request, 2_000)).toMatchObject({
      ok: true,
      type: "promote",
    });
    await expect.poll(() => calls).toEqual([[[Z], 30_000]]);
    // Row 024-01: `wakeCatchUp` crosses the desk, absent when not sent.
    await requestDaemon(socketPath, { ...request, testFiles: [], wakeCatchUp: true }, 2_000);
    await expect.poll(() => wakes).toEqual([undefined, true]);
    // Row 011-445: `selected` crosses the desk too, absent when not sent.
    await requestDaemon(socketPath, { ...request, selected: 7 }, 2_000);
    await expect.poll(() => counts).toEqual([undefined, undefined, 7]);
  });
});
