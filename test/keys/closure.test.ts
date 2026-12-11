import { describe, expect, it } from "vitest";
import {
  assembleClosure,
  createDeclaredInputs,
  declaredInputMatcher,
  isClosurePath,
  normalizeRelativePath,
  sameInputs,
  selectDeclaredInputs,
  unmatchedInputs,
} from "../../src/core/keys/closure.js";
import type { RunnerClosure } from "../../src/core/types/runner.js";

const testFile = { project: "unit", path: "test/a.test.ts" };

describe("normalizeRelativePath", () => {
  it("uses / separators and drops ./ and empty segments", () => {
    expect(normalizeRelativePath("./src//a.ts")).toBe("src/a.ts");
    expect(normalizeRelativePath("src\\util\\b.ts")).toBe("src/util/b.ts");
    expect(normalizeRelativePath("src/x/../a.ts")).toBe("src/a.ts");
  });

  it("rejects absolute paths and paths leaving the worktree", () => {
    expect(() => normalizeRelativePath("/abs/a.ts")).toThrow("/abs/a.ts");
    expect(() => normalizeRelativePath("C:\\abs\\a.ts")).toThrow("C:\\abs\\a.ts");
    expect(() => normalizeRelativePath("../outside.ts")).toThrow("../outside.ts");
    expect(() => normalizeRelativePath("")).toThrow();
  });
});

describe("isClosurePath (row 011-310, issue #166)", () => {
  it("takes what assembleClosure takes as an observed path", () => {
    for (const path of ["src/a.ts", "src\\util\\b.ts", "./src//a.ts", "data/", "./"]) {
      expect(isClosurePath(path), path).toBe(true);
    }
  });

  it("refuses an absolute path, one leaving the worktree, and a win32 path read on POSIX", () => {
    const refused = ["/abs/a.ts", "C:\\abs", "../outside.ts", "", String.raw`\home\agent\cache`];
    for (const path of refused) {
      expect(isClosurePath(path), path).toBe(false);
      expect(() => assembleClosure({ testFile, paths: [] }, [], [path])).toThrow();
    }
  });
});

describe("selectDeclaredInputs", () => {
  it("returns the files matching any policy input glob, sorted", () => {
    const files = ["test/data/b.json", "src/a.ts", "test/data/a.json", "fixtures/x.txt"];
    expect(selectDeclaredInputs(["test/data/*.json", "fixtures/**"], files)).toEqual([
      "fixtures/x.txt",
      "test/data/a.json",
      "test/data/b.json",
    ]);
    expect(selectDeclaredInputs([], files)).toEqual([]);
  });

  it("applies a list to every test file", () => {
    const files = ["fixtures/x.txt", "src/a.ts"];
    expect(selectDeclaredInputs(["fixtures/**"], files, "test/a.test.ts")).toEqual([
      "fixtures/x.txt",
    ]);
    expect(selectDeclaredInputs(["fixtures/**"], files, "test/b.test.ts")).toEqual([
      "fixtures/x.txt",
    ]);
  });

  describe("with a map from test-file glob to input globs (D3, D11 as amended)", () => {
    const files = ["dist/a.mjs", "dist/b.mjs", "fixtures/x.txt", "fixtures/y.json", "src/a.ts"];
    const inputs = {
      "test/harness/plugin.test.ts": ["dist/**"],
      "test/**/*.json.test.ts": ["fixtures/*.json"],
      "test/{a,b}.test.ts": ["fixtures/x.txt", "fixtures/*.json"],
    };

    it("applies only the input globs whose test-file glob matches the test file", () => {
      expect(selectDeclaredInputs(inputs, files, "test/harness/plugin.test.ts")).toEqual([
        "dist/a.mjs",
        "dist/b.mjs",
      ]);
      expect(selectDeclaredInputs(inputs, files, "test/deep/y.json.test.ts")).toEqual([
        "fixtures/y.json",
      ]);
      expect(selectDeclaredInputs(inputs, files, "test/a.test.ts")).toEqual([
        "fixtures/x.txt",
        "fixtures/y.json",
      ]);
      expect(selectDeclaredInputs(inputs, files, "test/other.test.ts")).toEqual([]);
    });

    it("selects every rule's inputs when no test file is named", () => {
      expect(selectDeclaredInputs(inputs, files)).toEqual([
        "dist/a.mjs",
        "dist/b.mjs",
        "fixtures/x.txt",
        "fixtures/y.json",
      ]);
    });

    it("answers per test file from one pass over the files", () => {
      const declared = createDeclaredInputs(inputs, files);
      expect(declared.for("test/harness/plugin.test.ts")).toEqual(["dist/a.mjs", "dist/b.mjs"]);
      expect(declared.for("test/b.test.ts")).toEqual(["fixtures/x.txt", "fixtures/y.json"]);
      expect(declared.for("src/a.ts")).toEqual([]);
      expect(declared.all).toEqual([
        "dist/a.mjs",
        "dist/b.mjs",
        "fixtures/x.txt",
        "fixtures/y.json",
      ]);
    });
  });
});

/*
 * Review wave 4.5, S5: a map key like "plugin.test.ts" matches no
 * worktree-relative path, and the runtime read stays outside every closure
 * while the user believes it was declared.
 */
describe("unmatchedInputs", () => {
  const testFiles = ["test/plugin.test.ts", "test/math.test.ts"];
  const files = [...testFiles, "dist/a.mjs", "fixtures/data.json"];

  it("names map keys that match no test file and input globs that match no file", () => {
    expect(
      unmatchedInputs(
        {
          "plugin.test.ts": ["dist/**"],
          "test/math.test.ts": ["fixtures/*.json", "fixture/*.json"],
          "**/plugin.test.ts": ["dist/**", "build/**"],
        },
        testFiles,
        files,
      ),
    ).toEqual({ testGlobs: ["plugin.test.ts"], inputGlobs: ["build/**", "fixture/*.json"] });
  });

  it("checks only input globs for a list", () => {
    expect(unmatchedInputs(["fixtures/**", "*.json"], testFiles, files)).toEqual({
      testGlobs: [],
      inputGlobs: ["*.json"],
    });
  });

  // Spec 018 D35: a negation that removes nothing its own rule held before it.
  it("names a dead negation per rule", () => {
    expect(
      unmatchedInputs(
        {
          "test/plugin.test.ts": ["fixtures/**", "!fixtures/*.json", "!fixtures/*.yaml"],
          "test/math.test.ts": ["dist/**", "!fixtures/*.json"],
        },
        testFiles,
        files,
      ),
    ).toEqual({ testGlobs: [], inputGlobs: ["!fixtures/*.json", "!fixtures/*.yaml"] });
  });

  it("names a negation that removes what an earlier negation already removed", () => {
    expect(
      unmatchedInputs(["fixtures/**", "!fixtures/**", "!fixtures/*.json"], testFiles, files),
    ).toEqual({ testGlobs: [], inputGlobs: ["!fixtures/*.json"] });
    expect(unmatchedInputs(["fixtures/**", "!fixtures/*.json"], testFiles, files)).toEqual({
      testGlobs: [],
      inputGlobs: [],
    });
  });

  it("finds nothing to say about an empty policy", () => {
    expect(unmatchedInputs([], testFiles, files)).toEqual({ testGlobs: [], inputGlobs: [] });
    expect(unmatchedInputs({}, testFiles, files)).toEqual({ testGlobs: [], inputGlobs: [] });
  });
});

describe("declaredInputMatcher", () => {
  it("tells a declared input of either shape", () => {
    const list = declaredInputMatcher(["a/**", "b/*"]);
    expect(list("a/x/y")).toBe(true);
    expect(list("b/x/y")).toBe(false);
    const map = declaredInputMatcher({ "test/a.test.ts": ["a/**"], "test/b.test.ts": ["b/*"] });
    expect(map("a/x")).toBe(true);
    expect(map("b/x")).toBe(true);
    expect(map("c/x")).toBe(false);
    expect(declaredInputMatcher([])("a")).toBe(false);
    expect(declaredInputMatcher({})("a")).toBe(false);
  });

  // Spec 018 D35: a union of per-rule matchers, never one flattened list.
  it("never lets one rule's ! cancel another rule's positive glob", () => {
    const matches = declaredInputMatcher({
      "e2e/*.e2e.ts": ["e2e/**/*.ts", "!e2e/*.e2e.ts"],
      "test/all.test.ts": ["e2e/login.e2e.ts"],
    });
    expect(matches("e2e/login.e2e.ts")).toBe(true);
    expect(matches("e2e/signup.e2e.ts")).toBe(false);
    expect(matches("e2e/page.ts")).toBe(true);
  });

  it("applies the order within a list", () => {
    const matches = declaredInputMatcher(["fixtures/**", "!fixtures/big/**"]);
    expect(matches("fixtures/a.json")).toBe(true);
    expect(matches("fixtures/big/a.json")).toBe(false);
  });
});

describe("createDeclaredInputs with negations (spec 018 D35)", () => {
  const files = ["e2e/page.ts", "e2e/a.e2e.ts", "e2e/b.e2e.ts", "fixtures/x.json"];

  it("selects per rule, in order, and unions the rules", () => {
    const declared = createDeclaredInputs(
      {
        "e2e/*.e2e.ts": ["e2e/**/*.ts", "!e2e/*.e2e.ts"],
        "e2e/a.e2e.ts": ["e2e/b.e2e.ts"],
      },
      files,
    );
    expect(declared.for("e2e/a.e2e.ts")).toEqual(["e2e/b.e2e.ts", "e2e/page.ts"]);
    expect(declared.for("e2e/b.e2e.ts")).toEqual(["e2e/page.ts"]);
    expect(declared.all).toEqual(["e2e/b.e2e.ts", "e2e/page.ts"]);
  });
});

describe("sameInputs", () => {
  it("compares lists in order and maps by their entries in any key order", () => {
    expect(sameInputs(["a"], ["a"])).toBe(true);
    expect(sameInputs(["a", "b"], ["b", "a"])).toBe(false);
    expect(sameInputs({ x: ["a"], y: ["b"] }, { y: ["b"], x: ["a"] })).toBe(true);
    expect(sameInputs({ x: ["a"] }, { x: ["b"] })).toBe(false);
    expect(sameInputs({ x: ["a"] }, ["a"])).toBe(false);
    expect(sameInputs([], {})).toBe(false);
  });
});

describe("assembleClosure", () => {
  const runner: RunnerClosure = {
    testFile,
    paths: ["src/b.ts", "./src/a.ts", "test/__snapshots__/a.test.ts.snap", "src/b.ts"],
  };

  it("adds the test file and declared inputs, sorts and de-duplicates", () => {
    const closure = assembleClosure(runner, ["test/data/x.json", "src/a.ts"]);
    expect(closure).toEqual({
      testFile,
      paths: [
        "src/a.ts",
        "src/b.ts",
        "test/__snapshots__/a.test.ts.snap",
        "test/a.test.ts",
        "test/data/x.json",
      ],
      complete: false,
      method: "static imports plus declared inputs",
    });
  });

  it("excludes node_modules at any depth", () => {
    const closure = assembleClosure(
      { testFile, paths: ["node_modules/x/index.js", "packages/a/node_modules/y.js", "src/a.ts"] },
      [],
    );
    expect(closure.paths).toEqual(["src/a.ts", "test/a.test.ts"]);
  });

  it("names the test file when a runner path is invalid", () => {
    expect(() => assembleClosure({ testFile, paths: ["/abs/x.ts"] }, [])).toThrow("test/a.test.ts");
  });
});
