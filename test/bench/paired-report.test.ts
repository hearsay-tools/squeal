import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, it } from "vitest";

import { meta, pair, plugins, saveRows } from "./paired-fixture.js";

const { summarize } = await import("../../bench/summarize.mjs" as string);
const { pairedComparison } = await import("../../bench/compare.mjs" as string);
const { trend } = await import("../../bench/trend.mjs" as string);

it("keeps missing legs as failures without pooled scores or trend columns per SHA", () => {
  const dir = mkdtempSync(join(tmpdir(), "bench-pair-"));
  try {
    writeFileSync(join(dir, "meta.json"), JSON.stringify(meta));
    const result = summarize(dir);
    expect(result.scorecard).toContain("FAILED");
    expect(result.scorecard).toContain("rust-def");
    expect(result.overall).toBeNull();
    const text = trend([{ ...result, meta, dir: "pair" }]);
    expect(text).toContain("ts-abc");
    expect(text).toContain("rust-def");
    expect(text).toContain("oxlint");
    expect(text).not.toContain("ref@");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
it("compares only complete common samples and keeps late observations", () => {
  const a = { "peak.pss": 100, wait: Infinity };
  const b = { "peak.pss": 75, wait: 200, busyAttempts: 1 };
  const text = pairedComparison(meta, { "ref@ts-abc": a, "ref@rust-def": b }, {}).join("\n");
  expect(text).toContain("-25%");
  expect(text).toContain("late");
  expect(text).not.toContain("busyAttempts");
  expect(
    pairedComparison(
      meta,
      { "ref@ts-abc": a, "ref@rust-def": b },
      { "ref@rust-def": ["stale"] },
    ).join("\n"),
  ).not.toContain("-25%");
});
it("grades matched proof only and never mistakes TS store execution time for lock contention", () => {
  const dir = mkdtempSync(join(tmpdir(), "bench-pair-"));
  try {
    const rust = pair(dir);
    const path = join(dir, "cells", "ref@rust-def");
    const result = summarize(dir);
    expect(result.gateFails).toEqual({ "ref@ts-abc": [], "ref@rust-def": [] });
    expect(result.scorecard).toContain("cold.firstResult ms");
    expect(result.scorecard).toContain("cold.publication ms");
    expect(result.scorecard).toContain("peak.pssPerRoot MiB");
    expect(result.diagnostics["ref@ts-abc"].sqliteBusyUs).toBeNull();
    expect(result.diagnostics["ref@rust-def"].sqliteBusyUs).toBe(15);
    expect(result.scores["ref@rust-def"]).toBeGreaterThan(0);
    writeFileSync(join(path, "cell.json"), JSON.stringify({ ...rust, errors: ["late"] }));
    expect(summarize(dir).scores).toEqual({ "ref@ts-abc": null, "ref@rust-def": null });
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

const { checkSession } = await import("../../bench/paired-sessions.mjs" as string);
it.each(plugins)(
  "rejects unrelated, incomplete or duplicated $backend waits before scoring either leg",
  ({ label, backend }) => {
    const dir = mkdtempSync(join(tmpdir(), "bench-pair-"));
    try {
      pair(dir);
      const path = join(dir, "cells", `ref@${label}`);
      const cell = JSON.parse(readFileSync(join(path, "cell.json"), "utf8"));
      const raw = readFileSync(join(path, "session-wt0.jsonl"), "utf8");
      expect(summarize(dir).correctness).toBe("pass");
      for (const change of [
        "wrong",
        "duplicate",
        "extra",
        "partial",
        "request",
        "revision",
        "lint",
      ]) {
        const rows = raw.split("\n").map((line) => JSON.parse(line));
        const edits = rows.filter((r) => r.kind === "step");
        const first = edits[0].selection,
          broad = edits[1].selection;
        const ts = backend === "ts";
        const tests = ts ? broad.testFiles : broad.tests;
        if (change === "duplicate") tests[1] = tests[0];
        if (change === "extra") tests.push(tests[0]);
        if (change === "partial") tests.pop();
        if (change === "request") {
          if (ts) first.paths[0].path = "src/m0.ts";
          else first.files = ["src/m0.ts"];
        }
        if (change === "revision") {
          if (ts) first.verdict.revision = 0;
          else edits[0].revision = 0;
        }
        if (change === "wrong") {
          if (ts) first.testFiles[0].path = "test/m0.test.ts";
          else first.tests = ["test/m0.test.ts"];
        }
        if (change === "wrong" || change === "lint") {
          if (ts) first.lint.files[0].path = "src/m0.ts";
          else first.lint = ["src/m0.ts"];
        }
        expect(checkSession(rows, meta.steps, cell), change).not.toEqual([]);
        saveRows(path, rows);
        expect(summarize(dir).scores, change).toEqual({ "ref@ts-abc": null, "ref@rust-def": null });
      }
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  },
);
it("grades only immediate writes and retains deferred holds in diagnostics", () => {
  const dir = mkdtempSync(join(tmpdir(), "bench-pair-"));
  try {
    const rust = pair(dir);
    const name = "ref@rust-def";
    const original = summarize(dir).scores[name];
    const writers = "writers" in rust.shutdown && rust.shutdown.writers;
    if (!writers) throw Error("missing Rust counters");
    const replay = () => {
      writeFileSync(join(dir, "cells", name, "cell.json"), JSON.stringify(rust));
      return summarize(dir);
    };
    Object.assign(writers.main, {
      holdsOver250ms: 1,
      maxHoldUs: 300000,
      recentHolds: [{ changes: 0 }],
    });
    const read = replay();
    expect(read.values[name]).toMatchObject({ "store.longWrites": 0, "store.longWrite.maxMs": 0 });
    expect(read.scores[name]).toBe(original);
    expect(read.diagnostics[name]).toMatchObject({ holdsOver250ms: 1, maxHoldUs: 300000 });
    Object.assign(writers.main, { writeHoldsOver250ms: 1, writeMaxHoldUs: 300000 });
    const write = replay();
    expect(write.values[name]).toMatchObject({
      "store.longWrites": 1,
      "store.longWrite.maxMs": 300,
    });
    expect(write.scores[name]).toBeLessThan(original);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
