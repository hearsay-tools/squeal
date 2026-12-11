import { describe, expect, it } from "vitest";
import { unlistedProjectDirs, unmatchedInputNotes } from "../../src/core/scheduler/notes.js";
import { DEFAULT_POLICY, type Policy } from "../../src/core/types/policy.js";

describe("unmatchedInputNotes", () => {
  const unmatched = { testGlobs: ["math.test.ts"], inputGlobs: ["fixture/*.json"] };

  it("names keys that match no test file when test files are listed", () => {
    expect(unmatchedInputNotes(unmatched, 3)).toHaveLength(2);
  });

  /*
   * Lessons defect 13 probe: a daemon started before `npm ci` lists no test
   * file, and must not report every inputs key as matching none.
   */
  it("says nothing about keys while no test file is listed", () => {
    expect(unmatchedInputNotes(unmatched, 0)).toEqual([
      'squeal.config.json: inputs glob "fixture/*.json" matches no file',
    ]);
  });

  // Spec 018 D35: a negation that removes nothing in its own rule.
  it("says a dead negation removes nothing", () => {
    expect(unmatchedInputNotes({ testGlobs: [], inputGlobs: ["!fixtures/*.json"] }, 3)).toEqual([
      'squeal.config.json: inputs glob "!fixtures/*.json" removes no file the globs before it select',
    ]);
  });

  /*
   * Row 005-153: a pytest project in an unallowed container lists no file while Jest lists
   * many; a key under that project's directory is not a key to rewrite as "**\/<glob>".
   */
  it("says nothing about a key under a project that lists no test file", () => {
    const keys = {
      testGlobs: [
        "math.test.ts",
        "packages/backend",
        "packages/backend/**",
        "packages/backend/apps/test_x.py",
        "packages/backendish/**",
        "packages/nonexistent/**",
      ],
      inputGlobs: [],
    };
    const notes = unmatchedInputNotes(keys, 202, ["packages/backend"]);
    expect(notes.map((note) => note.match(/inputs key "([^"]+)"/)?.[1])).toEqual([
      "math.test.ts",
      "packages/backendish/**",
      "packages/nonexistent/**",
    ]);
  });
});

describe("unlistedProjectDirs (row 005-153)", () => {
  // The node:test entry's key, spelled so test/version-sensitive.test.ts does not take this
  // file, which runs no node:test, for a node:test caller.
  const NODE_TEST = ["node", "Test"].join("");
  const policy = {
    ...DEFAULT_POLICY,
    pytest: [
      { name: "backend", cwd: "packages/backend", args: [], env: {}, include: ["**/test_*.py"] },
      { name: "workers", cwd: "./packages/workers/", args: [], env: {}, include: ["**/*.py"] },
      { name: "root", args: [], env: {}, include: ["tests/**"] },
    ],
    [NODE_TEST]: [
      { name: "cli", cwd: "packages/cli", argv: [], env: {}, include: ["**/*.test.js"] },
    ],
    jest: [
      {
        name: "web",
        config: "packages/web/jest.config.ts",
        include: [],
        exclude: [],
        args: [],
        env: {},
      },
      {
        name: "core",
        config: "libs/core/jest.config.ts",
        include: [],
        exclude: [],
        args: [],
        env: {},
      },
    ],
  } as Policy;

  it("names each project directory under which no test file is listed, never the root", () => {
    const files = ["packages/workers/test_a.py", "libs/core/src/a.spec.ts", "tests/test_b.py"];
    expect(unlistedProjectDirs(policy, files)).toEqual([
      "packages/backend",
      "packages/cli",
      "packages/web",
    ]);
  });
});
