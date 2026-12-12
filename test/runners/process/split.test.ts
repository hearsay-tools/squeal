import { describe, expect, it } from "vitest";
import { COMMAND_LINE_PATH_BYTES, commandLineBytes } from "../../../src/core/fs/command-line.js";
import type { AbsolutePath, RelativePath } from "../../../src/core/types/common.js";
import type { TestFileRef } from "../../../src/core/types/keys.js";
import { splitTier } from "../../../src/runners/process/split.js";
import { pytestPath, split } from "../../../src/runners/pytest/run/batches.js";

/*
 * Row 018-111: a tier's test files go on the runner's command line (Jest's
 * `--runTestsByPath`, pytest's arguments). Each batch holds at most
 * `batchSize` files and, now, at most `COMMAND_LINE_PATH_BYTES` of their
 * arguments, so a tier runs the same files whatever its size: in more
 * processes, never on a line the system refuses.
 */

const ref = (path: string): TestFileRef => ({ project: "p", path: path as RelativePath });
const asIs = (file: TestFileRef) => file.path;
const bytesOf = (batch: readonly TestFileRef[]) =>
  batch.reduce((sum, file) => sum + commandLineBytes(file.path), 0);

/** `count` test files of `width` bytes each, `ż` (two bytes) in every name. */
function files(count: number, width: number): TestFileRef[] {
  return Array.from({ length: count }, (_, i) => {
    const tail = `ż${i}.py`;
    return ref(`t/${"d".repeat(width - 2 - Buffer.byteLength(tail))}${tail}`);
  });
}

describe("splitTier (row 018-111)", () => {
  it("keeps the batch size while the paths fit, as before the row", () => {
    const tier = files(12, 20);
    expect(splitTier(tier, 5, asIs).map((b) => b.length)).toEqual([5, 5, 2]);
  });

  it("closes a batch at the byte bound, exactly at it and one byte past", () => {
    // 64 files of 255 bytes (256 counted) fill 16 KiB exactly.
    const exact = files(64, 255);
    expect(bytesOf(exact)).toBe(COMMAND_LINE_PATH_BYTES);
    expect(splitTier(exact, 1000, asIs).map((b) => b.length)).toEqual([64]);
    const over = [...exact.slice(0, 63), ref(`${"e".repeat(255)}x`)];
    expect(bytesOf(over)).toBe(COMMAND_LINE_PATH_BYTES + 1);
    expect(splitTier(over, 1000, asIs).map((b) => b.length)).toEqual([63, 1]);
  });

  it("runs every file once, in order, each batch within the bound", () => {
    const tier = files(2000, 120);
    const batches = splitTier(tier, 1_000_000, asIs);
    expect(batches.flat()).toEqual(tier);
    expect(batches.every((b) => bytesOf(b) <= COMMAND_LINE_PATH_BYTES)).toBe(true);
    expect(batches.length).toBe(Math.ceil(2000 / Math.floor(COMMAND_LINE_PATH_BYTES / 121)));
  });

  it("gives a file whose path alone is past the bound a batch of its own", () => {
    const long = ref(`t/${"l".repeat(COMMAND_LINE_PATH_BYTES)}.py`);
    const [a, b] = files(2, 30) as [TestFileRef, TestFileRef];
    expect(splitTier([a, long, b], 10, asIs)).toEqual([[a], [long], [b]]);
  });

  it("keeps a file `alone` names in its own batch, beside the open one", () => {
    const [a, b, c] = files(3, 30) as [TestFileRef, TestFileRef, TestFileRef];
    expect(splitTier([a, b, c], 10, asIs, (f) => f === b)).toEqual([[b], [a, c]]);
  });

  it("counts the argument the runner passes, not the stored path", () => {
    const tier = files(10, 100);
    const root = `/${"r".repeat(3900)}` as AbsolutePath;
    // Jest passes absolute paths: 4 of these fit 16 KiB.
    const absolute = splitTier(tier, 100, (f) => `${root}/${f.path}`);
    expect(absolute.map((b) => b.length)).toEqual([4, 4, 2]);
    // pytest passes paths from its cwd.
    const pytest = split(tier, 100, (f) => pytestPath(root, root, f));
    expect(pytest.map((b) => b.length)).toEqual([10]);
  });
});
