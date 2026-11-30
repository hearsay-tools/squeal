import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { wholeFileReasons } from "../../src/cli/status-wait-focus.js";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import { groupView, runnerOf } from "../../src/core/scheduler/slow.js";
import { readNamedFiles } from "../../src/core/status/standing.js";
import type { RevisionNumber } from "../../src/core/types/common.js";
import type { CheckKey, TestFileRef } from "../../src/core/types/keys.js";
import { DEFAULT_POLICY, type Policy } from "../../src/core/types/policy.js";
import { appendRevisions, fakeRepo, seedStore } from "./helpers.js";

/*
 * Card 10 (row 011-448): pins what the three policy readers answer today for a
 * policy with one Vitest project and one Jest project. Do not change those
 * readers in row 011-448; row 011-450 flips these assertions.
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

describe("Jest policy readers (today's answers; row 011-450 flips them)", () => {
  it("runnerOf gives vitest for a Jest project", () => {
    expect(runnerOf(POLICY, VITEST_PROJECT)).toBe("vitest");
    // today's answer; row 011-450 flips it
    expect(runnerOf(POLICY, JEST_PROJECT)).toBe("vitest");
  });

  it("groupView selects a Jest file under a runner: vitest user group", () => {
    const view = groupView(POLICY);
    expect(view.of(VITEST_FILE).name).toBe("vitest-only");
    // today's answer; row 011-450 flips it
    expect(view.of(JEST_FILE).name).toBe("vitest-only");
  });

  it("wholeFileReasons has no entry for a Jest file", () => {
    const dir = mkdtempSync(join(tmpdir(), "squeal-jest-readers-"));
    roots.push(dir);
    writeFileSync(
      join(dir, "squeal.config.json"),
      JSON.stringify({
        jest: [{ name: JEST_PROJECT, config: "web/jest.config.js" }],
      }),
    );
    const reasons = wholeFileReasons(dir, [VITEST_FILE, JEST_FILE]);
    expect(reasons.size).toBe(0);
    // today's answer; row 011-450 flips it
    expect(reasons.has(testFileId(JEST_FILE))).toBe(false);
  });

  it("readNamedFiles puts a queued Jest file in the vitest lane", () => {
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
    // today's answer; row 011-450 flips it
    expect(named?.pending).toMatchObject({ kind: "queued", lane: "vitest" });
  });
});
