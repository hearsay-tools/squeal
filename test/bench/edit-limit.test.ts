import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, expect, it } from "vitest";
import { pair, saveRows } from "./paired-fixture.js";
import { usedPair } from "./used-fixture.js";

const { editLimit, overLimit, slowEdits } = await import("../../bench/edit-limit.mjs" as string);
const { limitArgs } = await import("../../bench/paired-sessions.mjs" as string);
const { summarize } = await import("../../bench/summarize.mjs" as string);
const { LIMITS } = await import("../../bench/used-cell.mjs" as string);

const dirs: string[] = [];
afterEach(() => {
  for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});

it("shortens the limit after three edits in a row without a result, not after two", () => {
  const limit = editLimit({ editMs: 180_000, broadMs: 2_400_000 });
  const waits = () => [limit.editMs, limit.pushMs, limit.resultMs(20_000), limit.broadMs];
  const long = [180_000, 180_000, 160_000, 2_400_000];
  for (const outcome of ["timeout", "unparsed", "settled", "timeout", "timeout"]) {
    limit.after(outcome);
    expect(waits()).toEqual(long);
  }
  limit.after("timeout");
  expect(waits()).toEqual([60_000, 60_000, 40_000, 300_000]);
  // For the rest of the session, also when an edit is answered again.
  limit.after("settled");
  expect(limit.editMs).toBe(60_000);
  // The alert used the whole limit: one short look for the result.
  expect(limit.resultMs(70_000)).toBe(1000);
});

it("keeps the other cells' 60 s for an alert and 60 s more for its result", () => {
  const limit = editLimit({ broadMs: 300_000 });
  for (let i = 0; i < 4; i++) {
    expect([limit.editMs, limit.pushMs, limit.resultMs(59_000), limit.broadMs]).toEqual([
      undefined,
      60_000,
      60_000,
      300_000,
    ]);
    limit.after("timeout");
  }
  expect(limitArgs(undefined)).toEqual([]);
  expect(limitArgs(LIMITS)).toEqual(["--broad-wait", "2400000", "--edit-wait", "180000"]);
});

/** The `--wait` of every edit of a real session whose backend never has a result. */
function sessionWaits(args: string[]) {
  const dir = mkdtempSync(join(tmpdir(), "bench-session-"));
  dirs.push(dir);
  for (const path of ["plugin/hooks", "plugin/bin", "wt/src"])
    mkdirSync(join(dir, path), { recursive: true });
  writeFileSync(join(dir, "plugin/hooks/run"), "#!/bin/sh\ncat > /dev/null\n", { mode: 0o755 });
  const cli = `require("fs").appendFileSync(${JSON.stringify(join(dir, "calls"))}, process.argv.join(" ") + "\\n");
console.log(JSON.stringify({ wait: { outcome: "timeout" } }));`;
  writeFileSync(join(dir, "cli.cjs"), cli);
  const launcher = `#!/bin/sh\nexec node ${dir}/cli.cjs "$@"\n`;
  writeFileSync(join(dir, "plugin/bin/squeal"), launcher, { mode: 0o755 });
  writeFileSync(join(dir, "wt/src/core.ts"), "export const CORE_VERSION = 0;\n");
  const out = join(dir, "session.jsonl");
  const run = spawnSync(
    process.execPath,
    [
      join(import.meta.dirname, "../../bench/session.mjs"),
      ...["--root", join(dir, "wt"), "--plugin", join(dir, "plugin"), "--files", "40"],
      ...["--steps", "5", "--think-min", "0", "--think-max", "0", "--out", out, ...args],
    ],
    { encoding: "utf8", timeout: 60_000 },
  );
  expect(run.status, run.stderr).toBe(0);
  const calls = readFileSync(join(dir, "calls"), "utf8").split("\n");
  const waits = calls.flatMap((line) => /--wait (\d+)/.exec(line)?.[1] ?? []).map(Number);
  const rows = readFileSync(out, "utf8").trim().split("\n");
  return { waits, limits: rows.map((r) => JSON.parse(r).limitMs).filter(Boolean) };
}

it("gives a session's edits the limit of its cell", () => {
  expect(sessionWaits([])).toEqual({ waits: [60_000, 60_000, 60_000, 300_000], limits: [] });
  const { waits, limits } = sessionWaits(limitArgs(LIMITS));
  expect(limits).toEqual([180_000, 180_000, 180_000]);
  for (const ms of waits.slice(0, 3)) {
    expect(ms).toBeGreaterThan(150_000);
    expect(ms).toBeLessThanOrEqual(180_000);
  }
  // Three edits without a result: the broad edit only looks for one.
  expect(waits[3]).toBe(300_000);
});

const at = 1_000_000;
const benign = (verdictMs: number, change = {}) => ({
  kind: "step",
  type: "benign",
  wt: 1,
  step: 20,
  t: at,
  verdictMs,
  outcome: "settled",
  ...change,
});

it("names each edit past 60 s with the longest store lock beside it", () => {
  const holds = [
    { at: at - 200_000, ms: 95_000 },
    { at: at - 120_000, ms: 57_000 },
    { at: at - 80_000, ms: 300 },
    { at: at + 10, ms: 99_000 },
  ];
  const slow = { wt: 1, step: 20, type: "benign", overLimit: false };
  expect(slowEdits([benign(60_000), { ...benign(90_000), type: "broad" }], holds)).toEqual([]);
  expect(slowEdits([benign(90_000)], holds)).toEqual([
    { ...slow, ms: 90_000, waitedMs: 90_000, lockMs: 57_000 },
  ]);
  expect(slowEdits([benign(60_001)])).toEqual([
    { ...slow, ms: 60_001, waitedMs: 60_001, lockMs: null },
  ]);
  // No result is slow however soon the wait ended.
  expect(slowEdits([benign(2000, { outcome: "unparsed" })])).toEqual([
    { ...slow, ms: null, waitedMs: 2000, lockMs: null },
  ]);
});

it("gives a reason for a result or an alert after the edit's own limit, not at it", () => {
  const limitMs = 180_000;
  const over = (ms: number, change = {}) => overLimit([benign(ms, { limitMs, ...change })]);
  expect(over(180_000)).toEqual([]);
  expect(over(180_001)).toEqual([
    "wt1: no result within the limit: benign 20 took 180.001 s, limit 180 s",
  ]);
  // The shortened limit is the edit's own too.
  expect(over(60_001, { limitMs: 60_000 })).toHaveLength(1);
  // An alert is part of the edit's time, so this row cannot be written; it is refused anyway.
  expect(over(1000, { type: "break", pushMs: 180_001 })).toEqual([
    "wt1: no alert within the limit: break 20 took 180.001 s, limit 180 s",
  ]);
  // A broad edit has its own limit, and an older row or another cell's none.
  expect(over(1_500_000, { type: "broad" })).toEqual([]);
  expect(over(240_000, { limitMs: undefined })).toEqual([]);
});

/** A used-store pair whose one small edit took `ms` in the legs of `backends`. */
const slowPair = (backends: string[], ms = 90_000) =>
  usedPair(
    (cell) => {
      cell.used.locks = { samples: 9, maxMs: 80_000, over250ms: 1, longest: [{ at, ms: 80_000 }] };
    },
    (path, backend) => {
      const file = join(path, "session-wt0.jsonl");
      const rows = readFileSync(file, "utf8")
        .split("\n")
        .map((line) => JSON.parse(line));
      const edit = rows.find((r) => r.type === "benign");
      Object.assign(edit, { t: at + 85_000, limitMs: 180_000 });
      if (backends.includes(backend)) edit.verdictMs = ms;
      writeFileSync(file, rows.map((r) => JSON.stringify(r)).join("\n"));
    },
  );

it("fails a leg with an edit past its limit, whatever the other leg did", () => {
  const legs = ["ref@ts-abc", "ref@rust-def"];
  expect(slowPair(["ts", "rust"], 180_000).correctness).toBe("pass");
  for (const [ms, shown] of [
    [180_001, "180.001"],
    [240_000, "240"],
  ] as const) {
    const both = slowPair(["ts", "rust"], ms);
    const reason = `wt0: no result within the limit: benign 0 took ${shown} s, limit 180 s`;
    expect(both.correctness).toBe("failed");
    for (const leg of legs) expect(both.used[leg].errors).toEqual([reason]);
    expect(both.scorecard).toContain(`- ref@ts-abc: ${reason}`);
    expect(both.scorecard).toMatch(
      /Edits slower than 60 s \| failed leg: 1 of 1; .*past its limit/,
    );
  }
  const stable = slowPair(["ts"], 180_001);
  expect(stable.used["ref@ts-abc"].errors).toHaveLength(1);
  expect(stable.used["ref@rust-def"].errors).toEqual([]);
});

it("counts a used cell's edits within 60 s by their real time, and other cells' as before", () => {
  const legs = ["ref@ts-abc", "ref@rust-def"];
  const within = (result: { values: Record<string, Record<string, number>> }) =>
    legs.map((leg) => result.values[leg]?.["session.verdict.within60s"]);
  const [fast, usual, slow] = [42, 60_000, 90_000].map((ms) => slowPair(["ts", "rust"], ms));
  expect(within(fast)).toEqual([100, 100]);
  expect(within(usual)).toEqual([100, 100]);
  expect(within(slowPair(["ts", "rust"], 60_001))).toEqual([0, 0]);
  expect(within(slow)).toEqual([0, 0]);
  for (const leg of legs) expect(slow.scores[leg]).toBeLessThan(usual.scores[leg]);
  // Another cell's edit waits 60 s for its alert first: its result is late by its own rule.
  const dir = mkdtempSync(join(tmpdir(), "bench-other-"));
  dirs.push(dir);
  pair(dir);
  for (const leg of legs) {
    const path = join(dir, "cells", leg);
    const text = readFileSync(join(path, "session-wt0.jsonl"), "utf8");
    const rows = text.split("\n").map((line) => JSON.parse(line));
    for (const r of rows) if (r.type === "benign") r.verdictMs = 90_000;
    saveRows(path, rows);
  }
  const other = summarize(dir);
  expect(other.correctness).toBe("pass");
  expect(within(other)).toEqual([100, 100]);
});

it("passes a slow edit that stable has too and names it in the scorecard", () => {
  const named = "1 of 1; wt0 benign 0: 90 s (store lock 80 s)";
  const stable = slowPair(["ts"]);
  expect(stable.correctness).toBe("pass");
  expect(stable.scorecard).toContain(`| Edits slower than 60 s | ${named} | 0 of 1 |`);
  expect(stable.scorecard).toContain("| Limit for one edit | wt0 180 s | wt0 180 s |");
  const both = slowPair(["ts", "rust"]);
  expect(both.correctness).toBe("pass");
  expect(both.scorecard).toContain(`| Edits slower than 60 s | ${named} | ${named} |`);
});

it("fails a pair whose Rust leg has more slow edits than its TS leg, with both counts", () => {
  const beta = slowPair(["rust"]);
  expect(beta.correctness).toBe("failed");
  expect(beta.used["ref@rust-def"].errors).toEqual([
    "1 edits slower than 60 s, more than the TS leg's 0",
  ]);
  expect(beta.used["ref@ts-abc"].errors).toEqual([]);
  expect(beta.scorecard).toContain("| Leg | correct | **failed** |");
});
