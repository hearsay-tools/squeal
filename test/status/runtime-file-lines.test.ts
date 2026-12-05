import { describe, expect, it } from "vitest";
import { runtimeFilesLines } from "../../src/core/status/runtime-files.js";
import type { AppliedRuntimeReader, RuntimeFilesStatus } from "../../src/core/types/policy.js";

// Row 026-105: `--full` prints one line per runtime file path and reason,
// with the count of test files and their projects; `--json` keeps every reader.

const ENV = ".ai/qa/test-env.json";

function reader(
  project: string,
  path: string,
  conflicts: AppliedRuntimeReader["conflicts"],
  paths: readonly string[] = [],
): AppliedRuntimeReader {
  return { testFile: { project, path }, key: null, paths, conflicts, verified: true };
}

function status(readers: AppliedRuntimeReader[], pending = false): RuntimeFilesStatus {
  return { pending, readers, notes: [] };
}

const specs = (n: number, project = "e2e") =>
  Array.from({ length: n }, (_, i) =>
    reader(project, `e2e/spec-${String(i).padStart(3, "0")}.spec.ts`, [
      { path: ENV, reason: "missing" },
    ]),
  );

function body(lines: string[]): string[] {
  expect(lines.at(-1)).toBe("Cached test results do not prove a runtime server is alive.");
  return lines.slice(0, -1);
}

describe("runtimeFilesLines collapses readers of one path (row 026-105)", () => {
  it("prints one conflict line for 121 readers of one missing file", () => {
    expect(body(runtimeFilesLines(status(specs(121))))).toEqual([
      `Runtime file conflict: ${ENV} (missing) for 121 test files [e2e]`,
    ]);
  });

  it("prints two lines for two paths, and two for two reasons of one path", () => {
    const readers = [
      ...specs(3),
      reader("web", "web/a.spec.ts", [{ path: ".runtime/port.json", reason: "missing" }]),
      reader("web", "web/b.spec.ts", [{ path: ".runtime/port.json", reason: "missing" }]),
      reader("web", "web/c.spec.ts", [{ path: ENV, reason: "directory" }]),
      reader("api", "api/d.spec.ts", [{ path: ENV, reason: "directory" }]),
    ];
    expect(body(runtimeFilesLines(status(readers)))).toEqual([
      `Runtime file conflict: ${ENV} (missing) for 3 test files [e2e]`,
      "Runtime file conflict: .runtime/port.json (missing) for 2 test files [web]",
      `Runtime file conflict: ${ENV} (directory) for 2 test files [api, web]`,
    ]);
  });

  it("keeps today's line, naming the test file, for a single reader", () => {
    expect(body(runtimeFilesLines(status(specs(1))))).toEqual([
      `Runtime file conflict: ${ENV} (missing) [e2e:e2e/spec-000.spec.ts]`,
    ]);
  });

  it("omits the project list in a single-project repository", () => {
    expect(body(runtimeFilesLines(status(specs(2, ""))))).toEqual([
      `Runtime file conflict: ${ENV} (missing) for 2 test files`,
    ]);
  });

  it("collapses the observed-bytes lines the same way, under the pending prefix too", () => {
    const readers = [
      reader("e2e", "e2e/a.spec.ts", [], [ENV]),
      reader("e2e", "e2e/b.spec.ts", [], [ENV]),
      reader("unit", "unit/c.test.ts", [], [ENV, ".runtime/port.json"]),
    ];
    expect(body(runtimeFilesLines(status(readers)))).toEqual([
      `Runtime file: ${ENV} (observed bytes excluded by policy) for 3 test files [e2e, unit]`,
      "Runtime file: .runtime/port.json (observed bytes excluded by policy) [unit:unit/c.test.ts]",
    ]);
    expect(body(runtimeFilesLines(status(readers, true)))).toEqual([
      "Runtime files: pending policy; classification is unverified",
      `Last applied runtime file: ${ENV} (observed bytes excluded by policy) for 3 test files [e2e, unit]`,
      "Last applied runtime file: .runtime/port.json (observed bytes excluded by policy) [unit:unit/c.test.ts]",
    ]);
  });

  it("counts a test file once when it repeats one path", () => {
    const twice = reader("e2e", "e2e/a.spec.ts", [
      { path: ENV, reason: "missing" },
      { path: ENV, reason: "missing" },
    ]);
    expect(body(runtimeFilesLines(status([twice, ...specs(1)])))).toEqual([
      `Runtime file conflict: ${ENV} (missing) for 2 test files [e2e]`,
    ]);
  });

  it("leaves the status object, which --json prints, untouched", () => {
    const s = status(specs(121));
    const before = JSON.stringify(s);
    runtimeFilesLines(s);
    expect(JSON.stringify(s)).toBe(before);
    expect(s.readers).toHaveLength(121);
  });
});
