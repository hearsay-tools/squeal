import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { formatStatus } from "../../src/core/status/format-status.js";
import { readStatus } from "../../src/core/status/snapshot.js";
import { RUN_MISSING } from "../helpers/baseline.js";
import { type CatchUpFile, catchUpRepo, catchUpSide } from "./catch-up-fixture.js";

/*
 * Row 011-494 (spec 011 C4, first-seen re-runs, task 001-134): a file whose
 * runs read a new path every time ends `unknown` after 3 runs in a row. When
 * some of those paths did not exist (cezar's `index.html?view=…` under a
 * per-pid folder, `016-extensions/research/observer-url-query-paths.md`), the
 * reason says so and says what to do; with every path present it stays as it was.
 */
const S = "test/s.test.ts";
const FILES: CatchUpFile[] = [{ path: S, ms: 1, imports: ["src/s.ts"] }];
const OBSERVING = { observe: { runtimeInputs: true } } as const;

const TODAY = "3 runs in a row read paths no earlier run had read";
const ABSENT_CLAUSE =
  ", some of which did not exist: a path name that changes every run (a process id, a random suffix, a URL query) is a new input each time, so give it a fixed name";

/** S's status line after its runs each read `data/new-<n>.txt`, written first when `present`. */
async function statusLine(present: boolean): Promise<string> {
  const repo = catchUpRepo(FILES);
  const side = catchUpSide(repo, repo.main, {
    files: FILES,
    hostSlots: 4,
    policy: { ...RUN_MISSING, ...OBSERVING },
  });
  const run = side.runner.run.bind(side.runner);
  let n = 0;
  side.runner.run = async (files, options) => {
    const report = await run(files, options);
    return {
      ...report,
      observed: report.completedFiles.map((testFile) => {
        n += 1;
        const path = `data/new-${n}.txt`;
        if (present) {
          mkdirSync(join(side.root, "data"), { recursive: true });
          writeFileSync(join(side.root, path), `${n}\n`);
        }
        return { testFile, paths: [path], directories: [] };
      }),
    };
  };
  await side.scheduler.start();
  await side.quiet();
  expect(side.runner.runs.length).toBe(3);
  const status = formatStatus(readStatus(side.root), Date.now(), "squeal", { full: true });
  const line = status.split("\n").find((l) => l.includes(`${S}: ran, nothing recorded`));
  expect(line, status).toBeDefined();
  return line ?? "";
}

describe("a file left unknown by first-seen re-runs says when the new paths did not exist (row 011-494)", {
  timeout: 120_000,
}, () => {
  it("each run reads a new path that does not exist: the reason adds the fixed-name clause", async () => {
    const line = await statusLine(false);
    expect(line).toContain(`${TODAY}${ABSENT_CLAUSE} (paths: data/new-`);
  });

  it("each run reads a new path that exists: the reason stays as it was", async () => {
    const line = await statusLine(true);
    expect(line).toContain(`${TODAY} (paths: data/new-`);
    expect(line).not.toContain("did not exist");
  });
});
