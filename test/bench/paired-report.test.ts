import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, it } from "vitest";

const { summarize } = await import("../../bench/summarize.mjs" as string);
const { pairedComparison } = await import("../../bench/compare.mjs" as string);
const { trend } = await import("../../bench/trend.mjs" as string);
const plugins = [
  { label: "ts-abc", backend: "ts" },
  { label: "rust-def", backend: "rust" },
];
const cells = plugins.map((p) => ({
  name: `ref@${p.label}`,
  base: "ref",
  rep: 1,
  plugin: p.label,
  backend: p.backend,
  worktrees: 1,
  files: 500,
}));
const meta = {
  format: "squeal-pair/1",
  steps: 24,
  profile: "oxlint",
  plugins,
  cells,
  cpuModel: "machine",
  startedAt: "2026-01-02T03:04:05Z",
  repeat: 1,
};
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
function fixture(dir: string, backend: string) {
  mkdirSync(dir, { recursive: true });
  const proof = {
    files: 500,
    current: 500,
    checks: 3500,
    sources: 501,
    counts: 501,
    complexity: 501,
    crap: 501,
    uncovered: 501,
    manifests: 500,
    parts: 1000,
    lint: 501,
    revision: 0,
    statusRevision: 0,
    keysHash: "keys",
  };
  const memory = {
    pss: 4 * 2 ** 20,
    rss: 6 * 2 ** 20,
    pssPerRoot: 4 * 2 ** 20,
    rssPerRoot: 6 * 2 ** 20,
    cpuPct: 1,
  };
  const ok = { code: 0, ms: 20 };
  const writer = {
    holdsOver250ms: 0,
    busyUs: 5,
    busyAttempts: 1,
    checkpointBusy: 0,
    committedChanges: 15,
    waitUs: 10,
    maxHoldUs: 1500,
  };
  const integrity = { ok: true };
  const boundary = { bytes: 800, wal: 100, rows: { checks: 500 } };
  const cell = {
    backend,
    format: meta.format,
    profile: meta.profile,
    worktrees: 1,
    files: 500,
    clone: "same",
    errors: [],
    closed: true,
    phases: {
      startMain: ok,
      runAll: ok,
      analysisSettleMs: 1,
      baselineSettledMs: 6,
      impact: ok,
      plainVitest: ok,
      storeQuiet: { settled: true },
      sessions: [ok],
      startOthers: [],
      edits: 1,
    },
    integrity: { store: integrity, code: integrity, lint: integrity },
    baseline: [proof],
    final: [{ ...proof, revision: 1, statusRevision: 1, keysHash: "final" }],
    editHashes: [[["broad", null, "hash"]]],
    preflight: { failure: { outcome: "fail" }, recovery: { outcome: "pass" } },
    startup: [
      {
        spawn: 1,
        ready: 2,
        returned: 3,
        publication: [1, 4],
        firstResult: [4, 6],
        settled: 7,
        quiet: 9,
      },
    ],
    postStop: [
      {
        seconds: 0,
        elapsedMs: 1,
        memory,
        children: 1,
        db: { store: boundary, code: boundary, lint: boundary },
      },
    ],
    peak: memory,
    idle: memory,
    sessionCpuS: 1,
    logs: backend === "ts" ? { store: { longWrites: 0 }, storeProcess: { busyMs: 42 } } : undefined,
    shutdown:
      backend === "rust"
        ? { drained: true, writers: { main: writer, code: writer, lint: writer } }
        : [ok],
  };
  const hooks = ["session-start", "pre-tool-use", "post-tool-batch", "stop"].map((hook) => ({
    kind: "hook",
    hook,
    text: hook === "session-start" ? "SQUEAL · registered at revision 0" : null,
    ...ok,
  }));
  const edit = {
    kind: "step",
    step: 0,
    type: "broad",
    hash: "hash",
    ...ok,
    revision: 1,
    result: "pass",
    outcome: "settled",
    verdictMs: 42,
    selection: {
      tests: Array.from({ length: 500 }, (_, i) => `test/m${i}.test.ts`),
      lint: ["src/core.ts"],
    },
  };
  writeFileSync(
    join(dir, "session-wt0.jsonl"),
    [...hooks.slice(0, 3), edit, hooks[3], { kind: "end" }]
      .map((r) => JSON.stringify(r))
      .join("\n"),
  );
  writeFileSync(join(dir, "cell.json"), JSON.stringify(cell));
  return cell;
}
it("grades matched proof only and never mistakes TS store execution time for lock contention", () => {
  const dir = mkdtempSync(join(tmpdir(), "bench-pair-"));
  try {
    writeFileSync(
      join(dir, "meta.json"),
      JSON.stringify({ ...meta, steps: 1, cells: cells.map((c) => ({ ...c, exit: 0 })) }),
    );
    fixture(join(dir, "cells", "ref@ts-abc"), "ts");
    const path = join(dir, "cells", "ref@rust-def");
    const rust = fixture(path, "rust");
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
