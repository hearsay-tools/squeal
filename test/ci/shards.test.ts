import { describe, expect, it } from "vitest";
import {
  durationEstimator,
  packShards,
  shardCount,
  UNKNOWN_FILE_MS,
} from "../../src/core/ci/shards.js";
import { decodeBundle, type ResultsBundle } from "../../src/core/store/transfer-bundle.js";
import { exportOf } from "../shared/remote.js";
import { bundleOf } from "./select-kit.js";

/*
 * Spec 018 D38 (row 018-91): duration estimates, the shard count (a full
 * plan never 0) and deterministic LPT packing.
 */

function bundle(createdAt: number, files: [string, number][], project = "unit"): ResultsBundle {
  const body = bundleOf(
    [{ project }],
    files.map(([path, ms]) => ({ project, path, ms })),
  );
  const decoded = decodeBundle(exportOf("a".repeat(40), body));
  if (typeof decoded === "string") throw new Error(decoded);
  return { ...decoded, header: { ...decoded.header, createdAt } };
}

describe("D38 duration estimates", () => {
  it("takes the newest export's duration, else the project's 75th percentile, else 1000 ms", () => {
    const old = bundle(1, [
      ["a", 10],
      ["b", 20],
      ["c", 30],
      ["d", 40],
    ]);
    const recent = bundle(2, [["a", 99]]);
    const estimate = durationEstimator([old, recent]);
    expect(estimate("unit", "a")).toEqual({ ms: 99, known: true });
    expect(estimate("unit", "c")).toEqual({ ms: 30, known: true });
    // The newest export holding the project's durations is `recent`: its p75 is 99.
    expect(estimate("unit", "z")).toEqual({ ms: 99, known: false });
    expect(durationEstimator([old])("unit", "z")).toEqual({ ms: 30, known: false });
    expect(estimate("other", "z")).toEqual({ ms: UNKNOWN_FILE_MS, known: false });
  });
});

describe("D38 shard count", () => {
  it("never gives a full plan 0 shards", () => {
    expect(shardCount({ kind: "none" }, true, 0, 0)).toBe(1);
    expect(shardCount({ kind: "fixed", shards: 4 }, true, 0, 0)).toBe(4);
    expect(shardCount({ kind: "dynamic", targetSeconds: 60, maxShards: 5 }, true, 0, 0)).toBe(5);
  });

  it("sizes a selection by --target-seconds up to --max-shards, 0 when nothing is selected", () => {
    const dynamic = { kind: "dynamic", targetSeconds: 10, maxShards: 8 } as const;
    expect(shardCount(dynamic, false, 0, 0)).toBe(0);
    expect(shardCount(dynamic, false, 3, 1)).toBe(1);
    expect(shardCount(dynamic, false, 3, 25_000)).toBe(3);
    expect(shardCount(dynamic, false, 30, 1_000_000)).toBe(8);
    expect(shardCount({ kind: "none" }, false, 0, 0)).toBe(0);
    expect(shardCount({ kind: "none" }, false, 2, 5)).toBe(1);
    expect(shardCount({ kind: "fixed", shards: 3 }, false, 0, 0)).toBe(3);
  });
});

describe("D38 LPT packing", () => {
  it("puts the longest file first into the least loaded shard, ties by (project, path)", () => {
    const files = [
      { project: "p", path: "e", estimatedMs: 10 },
      { project: "p", path: "a", estimatedMs: 50 },
      { project: "p", path: "c", estimatedMs: 30 },
      { project: "p", path: "b", estimatedMs: 30 },
      { project: "p", path: "d", estimatedMs: 20 },
    ];
    const shards = packShards(files, 2);
    expect(
      shards.map((s) => [s.index, s.count, s.estimatedMs, s.files.map((f) => f.path)]),
    ).toEqual([
      [1, 2, 70, ["a", "d"]],
      [2, 2, 70, ["b", "c", "e"]],
    ]);
    expect(packShards([...files].reverse(), 2)).toEqual(shards);
    expect(packShards(files, 0)).toEqual([]);
    expect(packShards([], 3).map((s) => s.files)).toEqual([[], [], []]);
  });
});
