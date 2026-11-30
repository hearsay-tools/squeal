import { existsSync, readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { cliLogFor, timedStatus } from "../../src/cli/status-timing.js";
import { worktreeIdFor } from "../../src/core/fs/git-layout.js";
import { withStatusStore } from "../../src/core/status/open.js";
import type { AbsolutePath } from "../../src/core/types/common.js";
import { fakeRepo, seedStore } from "../status/helpers.js";

/*
 * Row 011-447 (#337): a status call slower than 5 s records where its time
 * went, naming its phases; a fast one writes none. The clock is the test's.
 */

function repo() {
  const made = fakeRepo();
  seedStore(made).close();
  const log = cliLogFor(made.commonDir as AbsolutePath, worktreeIdFor(made.main as AbsolutePath));
  return { root: made.main, log };
}

/**
 * A status call at process start + 1,000 ms that reads the store twice: the
 * first read takes 200 ms, then `gapMs` pass waiting for the sync, the
 * second read takes 100 ms, then 50 ms to print.
 */
function call(root: string, args: string[], gapMs: number, entry = true) {
  let t = 1_000;
  let err = "";
  const io = {
    stdout: () => {},
    stderr: (text: string) => (err += text),
    cwd: root,
    ...(entry ? { relaunch: ["node", "squeal"] } : {}),
  };
  const read = (ms: number) =>
    withStatusStore(root as AbsolutePath, {}, () => {
      t += ms;
      return 0;
    });
  const code = timedStatus(
    args,
    io,
    () => {
      read(200);
      t += gapMs;
      read(100);
      t += 50;
      return 3;
    },
    () => t,
  );
  return { code, err };
}

describe("a slow status call records its phases (row 011-447)", () => {
  it("past 5 s: one line in the worktree's CLI log naming each phase", () => {
    const { root, log } = repo();
    const { code, err } = call(root, ["--wait", "60000", "src/a.test.ts"], 4_000);
    expect(code).toBe(3);
    expect(err).toBe("");
    const lines = readFileSync(log, "utf8").trimEnd().split("\n");
    expect(lines).toHaveLength(1);
    expect(lines[0]).toMatch(
      /^\S+Z slow status call: 5350 ms \(start 1000 ms, store open \d+ ms, busy retries 0 ms \(0\), sync settle 4000 ms, reads 300 ms \(2\), render 50 ms\), exit 3: squeal status --wait 60000 src\/a\.test\.ts$/,
    );
  });

  it("under --json: one JSON line on stderr, no log line", () => {
    const { root, log } = repo();
    const { err } = call(root, ["--json"], 4_000);
    expect(existsSync(log)).toBe(false);
    const lines = err.trimEnd().split("\n");
    expect(lines).toHaveLength(1);
    expect(JSON.parse(lines[0] ?? "")).toEqual({
      slowStatusCall: expect.objectContaining({
        args: ["--json"],
        exit: 3,
        start: 1_000,
        busyRetries: 0,
        busyAttempts: 0,
        syncSettle: 4_000,
        reads: 300,
        readCount: 2,
        render: 50,
        total: 5_350,
      }),
    });
  });

  it("a fast call writes none", () => {
    const { root, log } = repo();
    const { err } = call(root, ["--json"], 100);
    expect(err).toBe("");
    expect(call(root, [], 100).err).toBe("");
    expect(existsSync(log)).toBe(false);
  });

  it("an in-process call counts from its own start, not its process's", () => {
    const { root, log } = repo();
    // 4,350 ms of its own: under the limit once the 1,000 ms before the call are not counted.
    call(root, [], 4_000, false);
    expect(existsSync(log)).toBe(false);
  });

  it("a read outside a timed call notes nothing", () => {
    const { root } = repo();
    withStatusStore(root as AbsolutePath, {}, () => 0);
    const { err } = call(root, ["--json"], 100);
    expect(err).toBe("");
  });
});
