import { describe, expect, it } from "vitest";
import { WorktreePaths } from "../../../src/core/fs/worktree-paths.js";
import type { AbsolutePath } from "../../../src/core/types/common.js";
import {
  type RawPatterns,
  vitestDiscovery,
  vitestTestPatterns,
} from "../../../src/runners/vitest/ci-patterns.js";

/*
 * Spec 018 D36 (row 018-89): what a part holds of the globs `vitest-ci.cjs`
 * recorded: relative to the repository, never an absolute path (D2), and
 * `unsupported` where one `exclude` cannot stand for Vitest's lists.
 */

const ROOT = "/repo" as AbsolutePath;
const paths = new WorktreePaths(ROOT);

function raw(change: Partial<RawPatterns> = {}): RawPatterns {
  return {
    root: ROOT,
    dir: null,
    include: ["**/*.test.ts"],
    exclude: ["**/node_modules/**"],
    includeSource: [],
    typecheck: { enabled: false, only: false, include: ["**/*.test-d.ts"], exclude: [] },
    ...change,
  };
}

describe("vitestTestPatterns (spec 018 D36)", () => {
  it("takes `dir` over `root` as the cwd, and omits it at the repository root", () => {
    expect(vitestTestPatterns(raw(), paths)).toEqual({
      include: ["**/*.test.ts"],
      exclude: ["**/node_modules/**"],
      dot: true,
    });
    const dir = vitestTestPatterns(
      raw({ root: "/repo/pkg" as AbsolutePath, dir: "/repo/pkg/src" as AbsolutePath }),
      paths,
    );
    expect(dir?.cwd).toBe("pkg/src");
  });

  it("records nothing for a project directory outside the repository, or none recorded", () => {
    expect(vitestTestPatterns(raw({ root: "/elsewhere" as AbsolutePath }), paths)).toBeUndefined();
    expect(vitestTestPatterns(null, paths)).toBeUndefined();
    expect(vitestTestPatterns(undefined, paths)).toBeUndefined();
  });

  it("folds in typecheck's include, alone with `only`, and refuses another typecheck exclude", () => {
    const typecheck = { enabled: true, only: false, include: ["**/*.test-d.ts"], exclude: [] };
    const same = { ...typecheck, exclude: ["**/node_modules/**"] };
    expect(vitestTestPatterns(raw({ typecheck: same }), paths)).toEqual({
      include: ["**/*.test.ts", "**/*.test-d.ts"],
      exclude: ["**/node_modules/**"],
      dot: true,
    });
    expect(vitestTestPatterns(raw({ typecheck: { ...same, only: true } }), paths)?.include).toEqual(
      ["**/*.test-d.ts"],
    );
    expect(vitestTestPatterns(raw({ typecheck }), paths)?.unsupported).toBe(true);
  });

  it("leaves an absolute glob out and marks the patterns unsupported", () => {
    const patterns = vitestTestPatterns(
      raw({ include: ["/repo/x/**/*.test.ts", "a/*.ts"] }),
      paths,
    );
    expect(patterns).toEqual({
      include: ["a/*.ts"],
      exclude: ["**/node_modules/**"],
      dot: true,
      unsupported: true,
    });
  });

  // Review 0.1.786 B2: an absolute operand inside a brace alternative or after `!` never reaches a part.
  it("leaves out a glob with an absolute brace alternative or a negated absolute path", () => {
    const patterns = vitestTestPatterns(
      raw({
        include: [
          "{/private/secret/*.test.ts,**/*.test.ts}",
          "!/private/secret/x.test.ts",
          "a/*.ts",
        ],
        exclude: ["{/private/skip,dist}", "!/private/keep"],
      }),
      paths,
    );
    expect(patterns).toEqual({ include: ["a/*.ts"], exclude: [], dot: true, unsupported: true });
    expect(JSON.stringify(patterns)).not.toContain("/private");
  });

  it("marks a brace without a comma unsupported (review 0.1.786 B1)", () => {
    expect(vitestTestPatterns(raw({ include: ["{foo}.test.ts"] }), paths)?.unsupported).toBe(true);
    expect(vitestTestPatterns(raw({ exclude: ["{foo}.test.ts"] }), paths)?.unsupported).toBe(true);
    expect(vitestTestPatterns(raw({ include: ["*.@(check).ts"] }), paths)?.unsupported).toBe(
      undefined,
    );
  });

  it("marks an extglob the compiler cannot read unsupported", () => {
    const patterns = vitestTestPatterns(raw({ include: ["**/!(skip).test.ts"] }), paths);
    expect(patterns?.unsupported).toBe(true);
  });
});

describe("vitestDiscovery (spec 018 D36)", () => {
  it("writes the root's projects relative to the repository, sorted, negations kept", () => {
    const discovery = {
      root: "/repo/web" as AbsolutePath,
      projects: ["packages/*", "!packages/old", "/repo/tools/vitest.config.ts"],
    };
    expect(vitestDiscovery(discovery, paths)).toEqual([
      "!web/packages/old",
      "tools/vitest.config.ts",
      "web/packages/*",
    ]);
  });

  it("is empty without projects, and absent when one leaves the repository or none was recorded", () => {
    expect(vitestDiscovery({ root: ROOT, projects: null }, paths)).toEqual([]);
    expect(vitestDiscovery({ root: ROOT, projects: ["../other/*"] }, paths)).toBeUndefined();
    expect(vitestDiscovery({ root: ROOT, projects: ["/elsewhere/*"] }, paths)).toBeUndefined();
    expect(vitestDiscovery(undefined, paths)).toBeUndefined();
  });

  it("is absent when a glob holds an absolute brace alternative or a negated absolute path (review 0.1.786 B2)", () => {
    const projects = (list: string[]) => vitestDiscovery({ root: ROOT, projects: list }, paths);
    expect(projects(["packages/*", "{apps/*,/private/x}"])).toBeUndefined();
    expect(projects(["packages/*", "!/private/x"])).toBeUndefined();
    expect(projects(["packages/*", "!!/private/x"])).toBeUndefined();
    // A negated absolute path inside the repository is written relative to it.
    expect(projects(["packages/*", "!/repo/packages/old"])).toEqual([
      "!packages/old",
      "packages/*",
    ]);
  });
});
