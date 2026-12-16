import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, it } from "vitest";

const load = (file: string) => import(join(import.meta.dirname, "../../bench", `${file}.mjs`));
const { summarize } = await load("summarize");
const { pairedComparison } = await load("compare");
const { trend } = await load("trend");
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
