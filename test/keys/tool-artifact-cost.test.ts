import { describe, expect, it } from "vitest";
import { isObservedToolArtifact, listedDirectory } from "../../src/core/keys/observed.js";

/*
 * Row 025-50 (spec 025 D14): `isObservedToolArtifact` answers most paths
 * without splitting them. Its answers equal the per-segment rule's, which
 * this test keeps as it was before the row.
 */

const DIRS = new Set([
  "__pycache__",
  ".pytest_cache",
  ".ruff_cache",
  ".mypy_cache",
  ".tox",
  ".nox",
  ".hypothesis",
  "__pypackages__",
]);

function perSegment(path: string): boolean {
  const target = listedDirectory(path) ?? path;
  if (target === "") return false;
  const segments = target.split("/");
  const last = segments[segments.length - 1] ?? "";
  if (last.endsWith(".pyc") || last.endsWith(".pyo")) return true;
  return segments.some((segment) => DIRS.has(segment) || segment.startsWith(".venv"));
}

const PARTS = [
  "src",
  "a.ts",
  ".venv",
  ".venv2",
  "venv",
  "__pycache__",
  "__init__.py",
  "__pypackages__",
  ".tox",
  ".toxic",
  ".nox",
  ".github",
  ".pytest_cache",
  ".ruff_cache",
  ".mypy_cache",
  ".hypothesis",
  "x.pyc",
  "x.pyo",
  "x.py",
  "_private",
  "a__pycache__",
  "pyc",
  ".",
];

/** Every path of up to three of `PARTS`, as a file and as a listing path. */
function paths(): string[] {
  const out = ["./", ""];
  for (const a of PARTS) {
    out.push(a, `${a}/`);
    for (const b of PARTS) {
      out.push(`${a}/${b}`, `${a}/${b}/`);
      for (const c of PARTS) out.push(`${a}/${b}/${c}`);
    }
  }
  return out;
}

describe("isObservedToolArtifact's cheap path (row 025-50)", () => {
  it("gives the per-segment rule's answer for every path", () => {
    const all = paths();
    const differing = all.filter((path) => isObservedToolArtifact(path) !== perSegment(path));
    expect(differing).toEqual([]);
    expect(all.filter(perSegment).length).toBeGreaterThan(1000);
    expect(all.filter((path) => !perSegment(path)).length).toBeGreaterThan(1000);
  });
});
