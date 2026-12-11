import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import type { SelectPlan } from "../../src/core/ci/select-types.js";
import type { ExportedResult } from "../../src/core/store/transfer-bundle.js";
import type { CheckKey } from "../../src/core/types/keys.js";
import { bundleOf, fileResult, type SelectRepo, selectRepo, TESTS } from "./select-kit.js";

/*
 * Review 0.1.787 B1 (row 018-91): D37 item 4 keeps a test file only when an
 * export holds a passing entry for it: a `kind: "file"` pass at the test
 * file's own key, and no result under that file failed or sits at another
 * key. A test the project skips inside a passing file still keeps it (the
 * coordinator, 2026-12-11: a skip is the project's choice). Closure
 * metadata alone, a pass of another file, results at another key, or a
 * skipped file prove nothing: the file is selected as `missing-from-export`,
 * and a matrix of such files is never empty.
 */

const repos: SelectRepo[] = [];
afterEach(() => {
  for (const repo of repos.splice(0)) repo.cleanup();
});

const FILES = [{ path: "a.test.ts" }, { path: "b.test.ts" }];

/** Main with an export of `results` published as a local results ref. */
function repoWith(results: (all: ExportedResult[]) => ExportedResult[]) {
  const repo = selectRepo({ "a.test.ts": "t\n", "b.test.ts": "t\n" });
  repos.push(repo);
  repo.pushMain();
  const body = bundleOf([{ project: "unit", patterns: TESTS }], FILES);
  repo.publish(repo.base, { ...body, results: results([...(body.results ?? [])]) }, "local");
  return { repo, body };
}

async function plan(repo: SelectRepo, args: string[] = []) {
  const outputs = join(repo.dir, "github-output");
  writeFileSync(outputs, "");
  const run = await repo.select(["--target-seconds", "60", "--github-output", ...args], {
    GITHUB_OUTPUT: outputs,
  });
  expect(run.code).toBe(0);
  return { plan: run.plan(), outputs: readFileSync(outputs, "utf8") };
}

const reasons = (p: SelectPlan) =>
  Object.fromEntries(p.projects.flatMap((x) => x.selected.map((f) => [f.path, f.reason])));

const testResult = (path: string, outcome: "pass" | "skip"): ExportedResult => ({
  ...fileResult({ path }),
  kind: "test",
  fullName: `${path} case`,
  outcome,
});

describe("ci select keeps only a file the export proves passed (review 0.1.787 B1)", () => {
  it("keeps both files when each has its own pass", async () => {
    const { repo } = repoWith((all) => all);
    const { plan: p, outputs } = await plan(repo);
    expect(p.projects[0]?.kept).toEqual(["a.test.ts", "b.test.ts"]);
    expect(outputs).toContain("selected_count=0\nshard_count=0\n");
  });

  it.each([
    ["no results at all", () => []],
    [
      "only another file's result",
      (all: ExportedResult[]) =>
        all.filter((r) => r.testPath === "b.test.ts").map((r) => ({ ...r, testPath: "b.test.ts" })),
    ],
    [
      "results at another key",
      (all: ExportedResult[]) => all.map((r) => ({ ...r, key: "other-key" as CheckKey })),
    ],
    [
      "a skipped file",
      (all: ExportedResult[]) => all.map((r) => ({ ...r, outcome: "skip" as const })),
    ],
  ])("selects a file with %s, and runs a shard for it", async (name, results) => {
    const { repo } = repoWith(results);
    const { plan: p, outputs } = await plan(repo);
    const expected =
      name === "only another file's result"
        ? { "a.test.ts": "missing-from-export" }
        : { "a.test.ts": "missing-from-export", "b.test.ts": "missing-from-export" };
    expect(reasons(p)).toEqual(expected);
    expect(p.full).toBe(false);
    const count = Object.keys(expected).length;
    expect(outputs).toContain(
      `full=false\nselected_count=${count}\nshard_count=1\nmatrix={"shard":[1]}\n`,
    );
  });

  it("keeps a passing file with a skipped test", async () => {
    const { repo } = repoWith((all) => [...all, testResult("a.test.ts", "skip")]);
    expect((await plan(repo)).plan.projects[0]?.kept).toEqual(["a.test.ts", "b.test.ts"]);
  });

  it("selects a passing file holding a test result at another key", async () => {
    const stale = { ...testResult("a.test.ts", "pass"), key: "other-key" as CheckKey };
    const { repo } = repoWith((all) => [...all, stale]);
    expect(reasons((await plan(repo)).plan)).toEqual({ "a.test.ts": "missing-from-export" });
  });

  it("keeps a file through a second export that holds its pass", async () => {
    const { repo, body } = repoWith(() => []);
    const file = repo.exportFile("passing.json.gz", repo.base, body);
    const { plan: p } = await plan(repo, [
      "--export",
      `refs/squeal/${repo.base}`,
      "--export",
      file,
    ]);
    expect(p.exports.map((e) => e.ignored)).toEqual([undefined, undefined]);
    expect(p.projects[0]?.kept).toEqual(["a.test.ts", "b.test.ts"]);
  });

  it("refuses an export holding a failed test: a full plan, never an empty matrix", async () => {
    const failed = {
      ...testResult("a.test.ts", "pass"),
      outcome: "fail" as ExportedResult["outcome"],
    };
    const { repo } = repoWith((all) => [...all, failed]);
    const { plan: p, outputs } = await plan(repo);
    expect(p.exports[0]?.ignored).toContain("malformed");
    expect(p).toMatchObject({ full: true, reasons: ["no-export"] });
    expect(outputs).toContain(
      'full=true\nselected_count=0\nshard_count=8\nmatrix={"shard":[1,2,3,4,5,6,7,8]}\n',
    );
  });
});
