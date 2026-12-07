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
      "Cuts: none of the evaluated import edge, import node or declared input candidates drops a test file alone.\n",
    );
  });

  it("says so when no edit in the window changed a file a test re-runs on", () => {
    const elsewhere = report(snapshot(tests, { edits: [{ at: 5, paths: ["README.md"] }] }));
    expect(elsewhere.byEdits).toEqual([]);
    expect(formatImpact(elsewhere)).toContain(
      "Files, by seconds one edit re-runs (no edit in the window changed a file a test re-runs on):\n",
    );
  });

  it("attributes each file its own reach on a multi-file edit, keeping the union for the window (review 0.1.779 B1)", () => {
    const disjoint = [
      testFile("test/a.test.ts", ["test/a.test.ts", "src/a.ts"], { seconds: 1 }),
      testFile("test/b.test.ts", ["test/b.test.ts", "src/b.ts"], { seconds: 100 }),
    ];
    const snap = snapshot(disjoint, { edits: [{ at: 10, paths: ["src/a.ts", "src/b.ts"] }] });
    const multi = report(snap);
    expect(multi.window?.rerunSeconds).toBe(101);
    expect(multi.files.map((f) => [f.path, f.seconds, f.editSeconds, f.editShare])).toEqual([
      ["src/b.ts", 100, 100, 100 / 101],
      ["src/a.ts", 1, 1, 1 / 101],
    ]);
    expect(multi.byEdits.map((f) => [f.path, f.editSeconds])).toEqual([
      ["src/b.ts", 100],
      ["src/a.ts", 1],
    ]);
    const namedA = report(snap, { paths: ["src/a.ts"] }).named?.[0];
    expect(namedA).toMatchObject({ path: "src/a.ts", seconds: 1, editSeconds: 1 });
  });

  it("does not inherit another file's seconds on a multi-file edit when a test has no recorded duration (review 0.1.779 B1)", () => {
    const unmeasured = [
      testFile("test/a.test.ts", ["test/a.test.ts", "src/a.ts"], { seconds: null }),
      testFile("test/b.test.ts", ["test/b.test.ts", "src/b.ts"], { seconds: 100 }),
    ];
    const multi = report(
      snapshot(unmeasured, { edits: [{ at: 10, paths: ["src/a.ts", "src/b.ts"] }] }),
    );
    expect(multi.window?.rerunSeconds).toBe(100);
    expect(multi.files.find((f) => f.path === "src/a.ts")).toMatchObject({
      seconds: 0,
      share: 0,
      editSeconds: 0,
      editShare: 0,
    });
    expect(multi.byEdits.map((f) => f.path)).toEqual(["src/b.ts"]);
  });
});
