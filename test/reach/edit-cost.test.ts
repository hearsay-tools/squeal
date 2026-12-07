import { describe, expect, it } from "vitest";
import { formatImpact } from "../../src/cli/reach-format.js";
import { buildReport, type ReportOptions } from "../../src/core/reach/report.js";
import type { ImpactSnapshot } from "../../src/core/reach/v3-types.js";
import { record, snapshot, testFile } from "./fixture.js";

/*
 * Row 015-118 (`lessons.md` "Edit reach, round 1", defect 11): the files
 * by the seconds the window's edits re-ran. As amended 2026-12-07 (row
 * 015-135), the text lists them, and only with no edit of a file a test
 * re-runs on does it list the files by what one edit re-runs.
 */

const OPTIONS: ReportOptions = { paths: null, limit: null, command: "squeal", listed: 3 };
const report = (snap: ImpactSnapshot, options: Partial<ReportOptions> = {}) =>
  buildReport(snap, { ...OPTIONS, ...options });

// Cezar's contract files: loaded by every test, never edited; its engine files: edited often, by fewer tests.
const contract = "src/contract.ts";
const engine = "src/engine.ts";
const tests = ["a", "b", "c", "d"].map((n, i) =>
  testFile(`test/${n}.test.ts`, [`test/${n}.test.ts`, contract, ...(i < 2 ? [engine] : [])], {
    seconds: 2,
    coverage: record([engine], [contract]),
  }),
);
const edits = [
  { at: 10, paths: [engine] },
  { at: 20, paths: [engine, "README.md"] },
  { at: 30, paths: [engine] },
];

describe("the list by the window's edits", () => {
  const r = report(snapshot(tests, { edits }));

  it("ranks the files the edits changed by the seconds those edits re-ran, and leaves the rest out", () => {
    expect(r.byEdits.map((e) => [e.path, e.edits, e.editSeconds])).toEqual([[engine, 3, 12]]);
    expect(r.moreByEdits).toBe(0);
    expect(r.files.map((f) => f.path)).toEqual([contract, engine]);
  });

  it("lists them in the text, each with its share of the window and what one edit re-runs", () => {
    expect(r.window?.rerunSeconds).toBe(12);
    expect(r.byEdits[0]?.editShare).toBe(1);
    const text = formatImpact(r);
    expect(text).toContain(
      "Files, by seconds re-run over the window's edits:\n" +
        "  1. src/engine.ts: 3 edits re-ran 12 s, 100% of the window's re-run seconds; one edit re-runs 2 test files, 4 s, 50% of the suite\n" +
        "     routes: import 4 s (alone 4 s); coverage: called 100%\n",
    );
    expect(text).not.toContain("Files, by seconds one edit re-runs");
  });

  it("applies --limit, as to the other lists", () => {
    const more = [...edits, { at: 40, paths: [contract] }];
    const limited = report(snapshot(tests, { edits: more }), { limit: 1 });
    expect(limited.byEdits.map((e) => e.path)).toEqual([engine]);
    expect(limited.moreByEdits).toBe(1);
    expect(formatImpact(limited)).toContain(
      "     routes: import 4 s (alone 4 s); coverage: called 100%\n" +
        "  … and 1 more; --offset 1 lists the next page, or --limit lists more.\n",
    );
    expect(report(snapshot(tests, { edits: more })).byEdits.map((e) => e.path)).toEqual([
      engine,
      contract,
    ]);
  });

  it("lists the files by what one edit re-runs when no edits are recorded", () => {
    const fresh = report(snapshot(tests));
    expect(fresh).toMatchObject({ window: null, byEdits: [], moreByEdits: 0 });
    const text = formatImpact(fresh);
    expect(text).toContain(
      "Edits: none recorded of files this worktree has (watch revisions in which HEAD did not move).\n",
    );
    expect(text).toContain(
      "\n\nFiles, by seconds one edit re-runs:\n  1. src/contract.ts: one edit re-runs 4 test files, 8 s, 100% of the suite\n",
    );
    expect(text).toContain(
      "Cuts: none found; no import edge, import node or declared input on the edited files' routes drops a test file alone.\n",
    );
  });

  it("says so when no edit in the window changed a file a test re-runs on", () => {
    const elsewhere = report(snapshot(tests, { edits: [{ at: 5, paths: ["README.md"] }] }));
    expect(elsewhere.byEdits).toEqual([]);
    expect(formatImpact(elsewhere)).toContain(
      "Files, by seconds one edit re-runs (no edit in the window changed a file a test re-runs on):\n",
    );
  });
});
