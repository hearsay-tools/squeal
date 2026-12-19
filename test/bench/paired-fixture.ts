import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
export const plugins = [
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
  files: 2,
}));
export const meta = {
  format: "squeal-pair/1",
  steps: 2,
  profile: "oxlint",
  plugins,
  cells,
  cpuModel: "machine",
  startedAt: "2026-01-02T03:04:05Z",
  repeat: 1,
};
function fixture(dir: string, backend: string) {
  mkdirSync(dir, { recursive: true });
  const proof = {
    files: 2,
    current: 2,
    checks: 14,
    sources: 3,
    counts: 3,
    complexity: 3,
    crap: 3,
    uncovered: 3,
    manifests: 2,
    parts: 7,
    lint: 3,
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
    writeHoldsOver250ms: 0,
    writeMaxHoldUs: 0,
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
    files: 2,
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
      edits: 2,
    },
    integrity: { store: integrity, code: integrity, lint: integrity },
    baseline: [proof],
    final: [{ ...proof, revision: 2, statusRevision: 2, keysHash: "final" }],
    editHashes: [
      [
        ["benign", 1, "edit"],
        ["broad", null, "hash"],
      ],
    ],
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
    shutdown: [ok],
    preStop:
      backend === "rust"
        ? { writers: { main: { ...writer }, code: writer, lint: writer } }
        : undefined,
  };
  const hooks = ["session-start", "pre-tool-use", "post-tool-batch", "stop"].map((hook) => ({
    kind: "hook",
    hook,
    text: hook === "session-start" ? "SQUEAL · registered at revision 0" : null,
    ...ok,
  }));
  const edit = (step: number, indices: number[]) => {
    const path = step ? "src/core.ts" : "src/m1.ts";
    const tests = indices.map((i) => `test/m${i}.test.ts`);
    const revision = step + 1;
    return {
      kind: "step",
      step,
      revision,
      ...(step ? { type: "broad", hash: "hash" } : { type: "benign", module: 1, hash: "edit" }),
      ...ok,
      result: "pass",
      outcome: "settled",
      verdictMs: 42,
      lintWitness:
        backend === "rust" ? { path, revision, outcome: "pass", blob: "current" } : undefined,
      selection: {
        paths: [{ path, kind: "source", selects: tests.length }],
        complete: true,
        testFiles: tests.map((path) => ({ path, state: "current", verdict: "pass" })),
        verdict: { revision, testFiles: tests.length },
        unmatched: [],
        leftForPause: [],
        lint: backend === "ts" ? { files: [{ path, tool: "oxlint", outcome: "pass" }] } : undefined,
      },
    };
  };
  saveRows(dir, [
    ...hooks.slice(0, 3),
    edit(0, [1]),
    ...hooks.slice(1, 3),
    edit(1, [1, 0]),
    hooks[3],
    { kind: "end" },
  ]);
  writeFileSync(join(dir, "cell.json"), JSON.stringify(cell));
  return cell;
}
export function saveRows(dir: string, rows: unknown[]) {
  writeFileSync(join(dir, "session-wt0.jsonl"), rows.map((r) => JSON.stringify(r)).join("\n"));
}
export function pair(dir: string) {
  writeFileSync(
    join(dir, "meta.json"),
    JSON.stringify({ ...meta, cells: cells.map((c) => ({ ...c, exit: 0 })) }),
  );
  fixture(join(dir, "cells", "ref@ts-abc"), "ts");
  return fixture(join(dir, "cells", "ref@rust-def"), "rust");
}
