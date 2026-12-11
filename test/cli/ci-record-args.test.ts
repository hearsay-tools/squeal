import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { manifestFor, parseRecord, type RecordArgs } from "../../src/cli/ci-record-args.js";
import { SELECT_FORMAT, type SelectPlan } from "../../src/core/ci/select-types.js";

/*
 * Spec 018 D39 (row 018-92): `squeal ci record`'s `--select`, `--shard`
 * and `--project`, optional beside `v0`'s `--out` (D20.1); a manifest that
 * does not read is a warning, a shard count it disagrees with a usage error.
 */

const temps: string[] = [];
afterEach(() => {
  for (const dir of temps.splice(0)) rmSync(dir, { recursive: true, force: true });
});

describe("ci record's arguments", () => {
  it("reads v0's form and D39's flags", () => {
    expect(parseRecord(["--out", "p", "--", "pnpm", "test"])).toEqual({
      out: "p",
      select: null,
      shard: null,
      projects: [],
      command: ["pnpm", "test"],
    });
    expect(
      parseRecord([
        "--select=m.json",
        "--shard",
        "2/3",
        "--project",
        "a",
        "--project=b",
        "--",
        "vitest",
        "run",
        "--shard",
        "1/2",
      ]),
    ).toEqual({
      out: null,
      select: "m.json",
      shard: { index: 2, count: 3 },
      projects: ["a", "b"],
      command: ["vitest", "run", "--shard", "1/2"],
    });
  });

  it.each([
    [["--shard", "1/2", "--", "x"], "--shard and --project filter a --select manifest"],
    [["--project", "a", "--", "x"], "--shard and --project filter a --select manifest"],
    [["--select", "m", "--shard", "3/2", "--", "x"], "--shard 3/2: write <i>/<n>"],
    [["--select", "m", "--shard", "0/2", "--", "x"], "--shard 0/2"],
    [["--select", "m", "--shard", "1", "--", "x"], "--shard 1:"],
    [["--select", "m", "--select", "n", "--", "x"], "--select is given more than once"],
    [["--select", "--", "x"], "--select names no manifest"],
    [["--select"], "--select names no manifest"],
    [["--watch", "--", "x"], 'unknown argument "--watch"'],
  ])("refuses %j", (args, error) => {
    const parsed = parseRecord(args);
    expect(parsed).toHaveProperty("error");
    expect((parsed as { error: string }).error).toContain(error);
  });
});

describe("the manifest ci record reads", () => {
  const plan: SelectPlan = {
    format: SELECT_FORMAT,
    to: { commit: null },
    exports: [],
    full: true,
    reasons: [],
    projects: [],
    shards: [
      { index: 1, count: 2, estimatedMs: 0, files: [] },
      { index: 2, count: 2, estimatedMs: 0, files: [] },
    ],
  };
  const args = (select: string | null, shard: RecordArgs["shard"]): RecordArgs => ({
    out: null,
    select,
    shard,
    projects: [],
    command: ["x"],
  });
  const dir = () => {
    const made = mkdtempSync(join(tmpdir(), "squeal-record-args-"));
    temps.push(made);
    writeFileSync(join(made, "plan.json"), JSON.stringify(plan));
    writeFileSync(join(made, "bad.json"), "{");
    return made;
  };

  it("reads it from the working directory", () => {
    expect(manifestFor(args("plan.json", { index: 1, count: 2 }), dir())).toEqual({ plan });
    expect(manifestFor(args(null, null), dir())).toEqual({ plan: null });
  });

  it("warns and runs everything when it does not read, split by hash under a shard", () => {
    const cwd = dir();
    const bad = manifestFor(args("bad.json", { index: 1, count: 2 }), cwd);
    expect(bad).toMatchObject({ plan: null });
    expect((bad as { warning: string }).warning).toMatch(
      /^--select bad\.json: the manifest is not JSON .*; every spec runs, split by hash for shard 1\/2$/,
    );
    const missing = manifestFor(args("none.json", null), cwd);
    expect((missing as { warning: string }).warning).toMatch(
      /^--select none\.json: it does not read \(ENOENT.*\); every spec runs$/,
    );
  });

  it("refuses a --shard count the manifest disagrees with", () => {
    expect(manifestFor(args("plan.json", { index: 1, count: 4 }), dir())).toEqual({
      error: "--shard 1/4 disagrees with the manifest's 2 shards",
    });
  });
});
