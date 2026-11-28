import { mkdirSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { codeStorePath } from "../../src/core/code/store/open.js";
import { CODE_SCHEMA_VERSION } from "../../src/core/code/store/schema.js";
import { storePaths } from "../../src/core/store/paths.js";
import type { CheckKey, TestFileRef } from "../../src/core/types/keys.js";
import type { FixtureRepo } from "../daemon/helpers.js";
import { featureRepo, gate, hasRecord, keepPolicy, keysNow } from "./code-gate-keep-kit.js";

/*
 * Row 011-440 (wave 132, `research/ci-flake-remaining.md`): the gate keeps
 * a completed file when the code store is still being created by another
 * process. `new DatabaseSync(path)` makes the file at schema version 0
 * before `migrate` sets it; the gate counts that store as missing, so the
 * keeper opens it with create, migrates it and writes the file. Before the
 * repair, the gate read such a store as unreadable and kept nothing.
 */

const SLOW = { timeout: 240_000 } as const;

const FEATURE: Readonly<Record<string, string>> = {
  "src/keep.ts": "export const quick = (x: number) => (x > 0 ? 1 : 0);\n",
  "test/quick.test.ts": `import { expect, it } from "vitest";\nimport { quick } from "../src/keep.ts";\n\nit("quick", () => {\n  expect(quick(1)).toBe(1);\n});\n`,
};

const QUICK: TestFileRef = { project: "", path: "test/quick.test.ts" };

describe("squeal code --base keeps a run while the code store is being created (row 011-440)", () => {
  let repo: FixtureRepo;

  beforeAll(() => {
    repo = featureRepo(keepPolicy("lookup-only"), FEATURE);
  });

  afterAll(() => repo?.cleanup());

  it("writes the completed file into a code store at schema version 0", SLOW, async () => {
    // The key before any store exists: the lookup creates none.
    const [quick] = await keysNow(repo, [QUICK]);
    mkdirSync(storePaths(repo.commonDir).dir, { recursive: true });
    // The file another process's `openCodeStore` has made and not yet migrated.
    new DatabaseSync(codeStorePath(repo.commonDir)).close();

    const run = await gate(repo, ["src/keep.ts"]);

    expect(run.ran).toEqual([QUICK.path]);
    expect(run.report.runs[0]?.completed, run.stderr).toEqual([QUICK.path]);
    expect(codeVersion(repo), run.stderr).toBe(CODE_SCHEMA_VERSION);
    expect(hasRecord(repo, quick as CheckKey), run.stderr).toBe(true);
  });
});

/** The code store's schema version, read-only. */
function codeVersion(repo: FixtureRepo): number {
  const db = new DatabaseSync(codeStorePath(repo.commonDir), { readOnly: true });
  try {
    return Number(db.prepare("PRAGMA user_version").get()?.user_version);
  } finally {
    db.close();
  }
}
