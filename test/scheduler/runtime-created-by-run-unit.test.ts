import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { RuntimeFiles, runtimeIdentity } from "../../src/core/keys/runtime-files.js";
import { movedRuntimePaths, unmadeRuntimePaths } from "../../src/core/scheduler/runtime-moved.js";
import type { RuntimeFileRule } from "../../src/core/types/policy.js";

/*
 * Row 026-111 (spec 026 D28.3 as amended 2026-12-06): a runtime file the
 * test run itself creates (`createdByRun`) keys, when missing, as when
 * present, and the run's end checks it is a regular file.
 */

const A = { project: "", path: "test/a.test.ts" };
const DATA = ".runtime/port.json";
const OTHER = ".runtime/other.json";
const roots: string[] = [];
afterEach(() => {
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});
function tree(files: Record<string, string> = {}) {
  const root = mkdtempSync(join(tmpdir(), "sq-created-"));
  roots.push(root);
  mkdirSync(join(root, ".runtime"));
  for (const [path, text] of Object.entries(files)) writeFileSync(join(root, path), text);
  return root;
}
const created: RuntimeFileRule = {
  project: "",
  tests: ["test/a.test.ts"],
  paths: [DATA],
  createdByRun: true,
};
const plain: RuntimeFileRule = { project: "", tests: ["test/**"], paths: [DATA, OTHER] };
const none = () => undefined;

describe("RuntimeFiles with createdByRun (row 026-111)", () => {
  it("applies a missing createdByRun path as present, for a verified walk and a tentative key", () => {
    const files = new RuntimeFiles([created], [], tree());
    const verified = files.classify(A, none);
    expect(verified).toEqual({
      paths: [DATA],
      conflicts: [],
      verified: true,
      createdByRun: [DATA],
    });
    // The steady-state key: the same runtime segment as with the file there.
    expect(runtimeIdentity(verified.paths, verified.missing)).toBe(runtimeIdentity([DATA]));
    expect(files.classify(A, none, true, true)).toEqual({
      paths: [DATA],
      conflicts: [],
      verified: true,
      createdByRun: [DATA],
    });
  });

  it("still names an unverified closure, and a directory or symlink still conflicts", () => {
    const root = tree();
    const files = new RuntimeFiles([created], [], root);
    expect(files.classify(A, none, false).conflicts).toEqual([
      { path: DATA, reason: "runner closure is unverified" },
    ]);
    mkdirSync(join(root, DATA));
    expect(files.classify(A, none).conflicts).toEqual([{ path: DATA, reason: "directory" }]);
    rmSync(join(root, DATA), { recursive: true });
    writeFileSync(join(root, "target"), "x");
    symlinkSync(join(root, "target"), join(root, DATA));
    expect(files.classify(A, none, true, true).conflicts).toEqual([
      { path: DATA, reason: "not a regular file" },
    ]);
  });

  it("is createdByRun only where every rule naming the path for the reader declares it", () => {
    const files = new RuntimeFiles([created, plain], [], tree());
    expect(files.createdByRun(A)).toEqual([]);
    const applied = files.classify(A, none);
    expect(applied.missing).toEqual([OTHER, DATA]);
    expect(applied.createdByRun).toBeUndefined();
    const both = new RuntimeFiles([created, { ...plain, paths: [OTHER] }], [], tree());
    expect(both.createdByRun(A)).toEqual([DATA]);
    expect(both.classify(A, none).missing).toEqual([OTHER]);
    const twice = new RuntimeFiles([created, { ...created, tests: ["test/**"] }], [], tree());
    expect(twice.createdByRun(A)).toEqual([DATA]);
  });

  it("names the createdByRun paths a run's end finds missing or not regular files", () => {
    const root = tree();
    const files = new RuntimeFiles([created], [], root);
    expect(files.unmade(A)).toEqual([DATA]);
    writeFileSync(join(root, DATA), "{}");
    expect(files.unmade(A)).toEqual([]);
    rmSync(join(root, DATA));
    mkdirSync(join(root, DATA));
    expect(files.unmade(A)).toEqual([DATA]);
    expect(new RuntimeFiles([plain], [], root).unmade(A)).toEqual([]);
  });
});

describe("a run's runtime policy (row 026-111)", () => {
  it("is the runtime identity while no createdByRun path is selected", () => {
    const files = new RuntimeFiles([plain], [], tree({ [DATA]: "{}" }));
    expect(files.runPolicy(A, files.classify(A, none))).toBe(
      runtimeIdentity([OTHER, DATA], [OTHER]),
    );
  });

  it("names the createdByRun paths, and the unmade ones apart from what a run compares", () => {
    const root = tree();
    const files = new RuntimeFiles([created], [], root);
    const atPick = files.runPolicy(A, files.classify(A, none));
    writeFileSync(join(root, DATA), "{}");
    const atEnd = files.runPolicy(A, files.classify(A, none));
    expect(atPick).not.toBe(atEnd);
    // Created by the run: nothing moved, nothing unmade.
    expect(unmadeRuntimePaths(atPick, atEnd)).toEqual([]);
    expect(movedRuntimePaths(atPick, atEnd)).toEqual([]);
    // Not created: unmade at the end, whatever else moved.
    expect(unmadeRuntimePaths(atEnd, atPick)).toEqual([DATA]);
    rmSync(join(root, DATA));
    mkdirSync(join(root, DATA));
    const directory = files.runPolicy(A, files.classify(A, none));
    expect(unmadeRuntimePaths(atEnd, directory)).toEqual([DATA]);
  });

  it("moves when createdByRun flips, and names nothing unmade that was not createdByRun at pick", () => {
    const root = tree();
    const declared = new RuntimeFiles([created], [], root);
    const undeclared = new RuntimeFiles([{ ...created, createdByRun: false }], [], root);
    const was = undeclared.runPolicy(A, undeclared.classify(A, none));
    const is = declared.runPolicy(A, declared.classify(A, none));
    expect(movedRuntimePaths(was, is)).toEqual([DATA]);
    expect(unmadeRuntimePaths(was, is)).toEqual([]);
    writeFileSync(join(root, DATA), "{}");
    const present = undeclared.runPolicy(A, undeclared.classify(A, none));
    const flipped = declared.runPolicy(A, declared.classify(A, none));
    expect(movedRuntimePaths(present, flipped)).toEqual([DATA]);
  });
});
