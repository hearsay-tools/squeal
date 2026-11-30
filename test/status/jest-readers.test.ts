import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { wholeFileReasons } from "../../src/cli/status-wait-focus.js";
import { coverageProblems, resolveGroups } from "../../src/core/daemon/check-groups.js";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import { readSnapshot } from "../../src/core/reach/read.js";
import { buildReport } from "../../src/core/reach/report.js";
import { fileRunners } from "../../src/core/scheduler/deferred-keying.js";
import { groupView, runnerOf } from "../../src/core/scheduler/slow.js";
import { readNamedFiles } from "../../src/core/status/standing.js";
import type { RevisionNumber } from "../../src/core/types/common.js";
import type { CheckKey, TestFileRef } from "../../src/core/types/keys.js";
import { DEFAULT_POLICY, type Policy } from "../../src/core/types/policy.js";
import { appendRevisions, fakeRepo, seedStore } from "./helpers.js";

/*
 * Card 10 (row 011-450): verifies what the policy readers answer for a
 * policy with one Vitest project and one Jest project.
 */

const JEST_PROJECT = "web";
const VITEST_PROJECT = "unit";

const JEST_FILE: TestFileRef = {
  project: JEST_PROJECT,
  path: "web/app.test.ts",
};

const VITEST_FILE: TestFileRef = {
  project: VITEST_PROJECT,
  path: "src/unit.test.ts",
};

const POLICY: Policy = {
  ...DEFAULT_POLICY,
  jest: [
    {
      name: JEST_PROJECT,
      config: "web/jest.config.js",
      include: [],
      exclude: [],
      args: [],
      env: {},
    },
  ],
  checks: [
    {
      name: "vitest-only",
      at: "pause",
      runner: "vitest",
      tests: ["**/*.test.ts"],
    },
  ],
};

const roots: string[] = [];

afterEach(() => {
  for (const dir of roots.splice(0)) rmSync(dir, { recursive: true, force: true });
});

describe("Jest policy readers (row 011-450)", () => {
  it("runnerOf gives jest for a Jest project", () => {
    expect(runnerOf(POLICY, VITEST_PROJECT)).toBe("vitest");
    expect(runnerOf(POLICY, JEST_PROJECT)).toBe("jest");
  });

  it("groupView leaves a Jest file out of a runner: vitest user group, while slow.include still marks it", () => {
    const view = groupView(POLICY);
    expect(view.of(VITEST_FILE).name).toBe("vitest-only");
    expect(view.of(JEST_FILE).name).toBe("tests");

    const slowPolicy: Policy = {
      ...POLICY,
      slow: {
        ...POLICY.slow,
        include: ["web/**"],
      },
    };
    const slow = groupView(slowPolicy);
    expect(slow.of(VITEST_FILE).name).toBe("vitest-only");
    expect(slow.of(JEST_FILE).name).toBe("slow");
  });

  it("wholeFileReasons says Jest runs whole files only for a Jest file", () => {
    const dir = mkdtempSync(join(tmpdir(), "squeal-jest-readers-"));
    roots.push(dir);
    writeFileSync(
      join(dir, "squeal.config.json"),
      JSON.stringify({
        jest: [{ name: JEST_PROJECT, config: "web/jest.config.js" }],
      }),
    );
    const reasons = wholeFileReasons(dir, [VITEST_FILE, JEST_FILE]);
    expect(reasons.size).toBe(1);
    expect(reasons.get(testFileId(JEST_FILE))).toBe("Jest runs whole files only");
  });

  it("readNamedFiles puts a queued Jest file in the jest lane", () => {
    const repo = fakeRepo();
    const store = seedStore(repo);
    writeFileSync(
      join(repo.main, "squeal.config.json"),
      JSON.stringify({
        jest: [{ name: JEST_PROJECT, config: "web/jest.config.js" }],
      }),
    );
    store.worktrees.upsert({
      id: repo.mainId,
      root: repo.main,
      commonDir: repo.commonDir,
      isMain: true,
      registeredAt: 1,
      daemon: null,
    });
    appendRevisions(store, repo.mainId, 1, { head: null, dirty: false });
    store.testFileKeys.upsertMany([
      {
        worktreeId: repo.mainId,
        testFile: JEST_FILE,
        key: "key-jest" as CheckKey,
        revision: 1 as RevisionNumber,
        pending: "queued",
      },
    ]);
    const [named] = readNamedFiles(
      store,
      repo.mainId,
      repo.main,
      [JEST_FILE],
      { state: "down", since: null },
      1_000,
    );
    expect(named?.pending).toMatchObject({ kind: "queued", lane: "jest" });
  });

  it("coverageProblems reports that a Jest-only runner: vitest group selects no check", () => {
    const groups = resolveGroups(POLICY);
    expect(
      coverageProblems(groups, [
        { kind: "test", runner: runnerOf(POLICY, JEST_PROJECT), ...JEST_FILE },
      ]),
    ).toEqual(['"checks" group "vitest-only": it selects no check']);
  });

  it("fileRunners omits Jest files and keeps grouped runners", () => {
    expect(fileRunners(POLICY, [JEST_FILE])).toEqual([]);
    expect(fileRunners(POLICY, [JEST_FILE, VITEST_FILE])).toEqual(["vitest"]);
  });

  it("reach reads a Jest file's runner as jest and labels it Jest", () => {
    const repo = fakeRepo();
    const store = seedStore(repo);
    writeFileSync(
      join(repo.main, "squeal.config.json"),
      JSON.stringify({
        jest: [{ name: JEST_PROJECT, config: "web/jest.config.js" }],
      }),
    );
    store.worktrees.upsert({
      id: repo.mainId,
      root: repo.main,
      commonDir: repo.commonDir,
      isMain: true,
      registeredAt: 1,
      daemon: null,
    });
    appendRevisions(store, repo.mainId, 1, { head: null, dirty: false });
    store.testFileKeys.upsertMany([
      {
        worktreeId: repo.mainId,
        testFile: JEST_FILE,
        key: "key-jest" as CheckKey,
        revision: 1 as RevisionNumber,
        pending: null,
      },
    ]);
    const { snapshot } = readSnapshot({ store, root: repo.main, code: null });
    expect(snapshot.testFiles).toHaveLength(1);
    expect(snapshot.testFiles[0]?.runner).toBe("jest");

    const report = buildReport(
      {
        ...snapshot,
        coverage: { on: true, coverageEnabled: true, complexityEnabled: true },
        testFiles: snapshot.testFiles.map((tf) => ({ ...tf, coverage: { kind: "unknown" } })),
      },
      { paths: null, limit: null, command: "squeal", listed: 1 },
    );
    expect(report.unmeasured).toEqual(["Jest"]);
  });
});
