import { describe, expect, it } from "vitest";
import type { NamedPart } from "../../src/core/ci/export-check.js";
import { exportPatterns, nodeTestPatterns } from "../../src/core/ci/export-patterns.js";
import type { Part, PartProject } from "../../src/core/ci/parts.js";
import type { ExportedTestPatterns } from "../../src/core/store/transfer-bundle.js";
import { DEFAULT_POLICY, type NodeTestProject } from "../../src/core/types/policy.js";

/*
 * Spec 018 D36 (row 018-89): which patterns `ci export` writes when the
 * parts of one project or the root's globs disagree, and what it makes of
 * a `nodeTest` entry.
 */

const A: ExportedTestPatterns = { include: ["**/*.test.ts"], exclude: [], dot: true };

function part(projects: Partial<PartProject>[]): NamedPart {
  const full = projects.map((p) => ({ descriptor: { project: "web" }, ...p }) as PartProject);
  return { file: "p.json", part: { projects: full } as unknown as Part };
}

const ENTRY: NodeTestProject = { name: "unit", argv: [], env: {}, include: ["test/*.test.js"] };

describe("exportPatterns (spec 018 D36)", () => {
  it("takes the patterns the parts agree on, and marks them unsupported when they differ", () => {
    const agreed = exportPatterns(
      [part([{ testPatterns: A }]), part([{ testPatterns: A }])],
      DEFAULT_POLICY,
    );
    expect(agreed.testPatterns.get("web")).toEqual(A);
    const other = { ...A, include: ["**/*.spec.ts"] };
    const differ = exportPatterns(
      [part([{ testPatterns: A }]), part([{ testPatterns: other }])],
      DEFAULT_POLICY,
    );
    expect(differ.testPatterns.get("web")).toEqual({ ...A, unsupported: true });
  });

  it("keeps the patterns of a part that has them beside an older one", () => {
    const mixed = exportPatterns([part([{}]), part([{ testPatterns: A }])], DEFAULT_POLICY);
    expect(mixed.testPatterns.get("web")).toEqual(A);
  });

  it("writes the root's globs when every part that has them agrees, and none otherwise", () => {
    const one = exportPatterns(
      [part([{ projectDiscovery: ["packages/*"] }]), part([{}])],
      DEFAULT_POLICY,
    );
    expect(one.projectDiscovery).toEqual({ vitest: ["packages/*"] });
    const two = exportPatterns(
      [part([{ projectDiscovery: ["packages/*"] }]), part([{ projectDiscovery: ["apps/*"] }])],
      DEFAULT_POLICY,
    );
    expect(two.projectDiscovery).toBeUndefined();
    expect(exportPatterns([part([{}])], DEFAULT_POLICY).projectDiscovery).toBeUndefined();
  });

  // Review 0.1.786 B2: a part is read from disk; its globs pass the recorder's rule again.
  it("leaves out a part's glob with an absolute operand, and its root globs", () => {
    const unsafe: ExportedTestPatterns = {
      include: ["{/private/x/*.test.ts,**/*.test.ts}", "src/*.test.ts"],
      exclude: ["!/private/y"],
      dot: true,
    };
    const merged = exportPatterns(
      [part([{ testPatterns: unsafe, projectDiscovery: ["{packages/*,/private/z}"] }])],
      DEFAULT_POLICY,
    );
    expect(merged.testPatterns.get("web")).toEqual({
      include: ["src/*.test.ts"],
      exclude: [],
      dot: true,
      unsupported: true,
    });
    expect(merged.projectDiscovery).toBeUndefined();
    const beside = exportPatterns(
      [part([{ projectDiscovery: ["packages/*"] }]), part([{ projectDiscovery: ["!/private/z"] }])],
      DEFAULT_POLICY,
    );
    expect(beside.projectDiscovery).toBeUndefined();
    expect(JSON.stringify([...merged.testPatterns.values()])).not.toContain("/private");
  });

  it("writes every nodeTest entry's patterns by its name", () => {
    const policy = { ...DEFAULT_POLICY, nodeTest: [ENTRY] };
    expect(exportPatterns([], policy).testPatterns.get("unit")?.include).toEqual([
      "test/*.test.js",
    ]);
  });
});

describe("nodeTestPatterns (spec 018 D36)", () => {
  it("normalizes cwd as the adapter resolves it", () => {
    expect(nodeTestPatterns(ENTRY)?.cwd).toBeUndefined();
    expect(nodeTestPatterns({ ...ENTRY, cwd: "." })?.cwd).toBeUndefined();
    expect(nodeTestPatterns({ ...ENTRY, cwd: "./a//b/" })?.cwd).toBe("a/b");
  });

  it("records nothing for a cwd outside the repository", () => {
    expect(nodeTestPatterns({ ...ENTRY, cwd: "../other" })).toBeUndefined();
    expect(nodeTestPatterns({ ...ENTRY, cwd: "/abs" })).toBeUndefined();
  });

  it("leaves out an entry's glob with an absolute operand (review 0.1.786 B2)", () => {
    const patterns = nodeTestPatterns({
      ...ENTRY,
      include: ["{/private/x/*.test.js,test/*.test.js}", "test/*.test.js"],
      exclude: ["{/private/skip,b}.js"],
    });
    expect(patterns?.include).toEqual(["test/*.test.js"]);
    expect(patterns?.exclude).toEqual([
      "**/node_modules",
      "**/node_modules/**",
      "**/.git",
      "**/.git/**",
    ]);
    expect(patterns?.unsupported).toBe(true);
    expect(JSON.stringify(patterns)).not.toContain("/private");
  });

  it("marks a glob the shared compiler reads otherwise than the adapter unsupported", () => {
    // `createInputMatcher` reads `(` and `|` literally; the compiler as an extglob.
    expect(nodeTestPatterns({ ...ENTRY, include: ["test/*.test.?(c|m)js"] })?.unsupported).toBe(
      true,
    );
    expect(nodeTestPatterns({ ...ENTRY, exclude: ["[^a].js"] })?.unsupported).toBe(true);
    expect(nodeTestPatterns(ENTRY)?.unsupported).toBeUndefined();
  });
});
