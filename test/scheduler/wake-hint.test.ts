import { describe, expect, it } from "vitest";
import {
  anyTestRelevant,
  isRunnerConfigPath,
  type WakeHintSources,
} from "../../src/core/scheduler/wake-hint.js";
import type { RelativePath } from "../../src/core/types/common.js";
import { DEFAULT_POLICY, type Policy } from "../../src/core/types/policy.js";

/*
 * Spec 026 D14.4 (row 026-44): which paths wake a dormant remote, decided
 * with no runner host. The rule errs toward waking: with no closure index
 * of its own, any code file wakes; a docs file outside every stored closure
 * never does.
 */

function sources(given: Partial<WakeHintSources> = {}): WakeHintSources {
  return {
    policy: DEFAULT_POLICY,
    listed: new Set(),
    inClosureIndex: () => false,
    hasClosureIndex: true,
    storedClosurePaths: () => new Set(),
    isEnvironmentInput: () => false,
    ...given,
  };
}

const relevant = (paths: string[], given?: Partial<WakeHintSources>, added: string[] = []) =>
  anyTestRelevant(paths as RelativePath[], sources(given), added as RelativePath[]);

describe("the wake hint (spec 026 D14.4)", () => {
  it("a docs file outside every closure is not test-relevant", () => {
    expect(relevant(["docs/foo.md", "README.md"])).toBe(false);
    expect(relevant(["docs/foo.md"], { hasClosureIndex: false })).toBe(false);
    expect(relevant([])).toBe(false);
  });

  it("a listed test file or a path of this worktree's closure index is", () => {
    expect(relevant(["test/a.test.ts"], { listed: new Set(["test/a.test.ts"]) })).toBe(true);
    expect(relevant(["src/a.ts"], { inClosureIndex: (path) => path === "src/a.ts" })).toBe(true);
    expect(relevant(["src/unread.ts"])).toBe(false);
  });

  it("a path of a closure the store holds is, a docs file there too", () => {
    const stored = () => new Set(["docs/fixture.md"]);
    expect(relevant(["docs/fixture.md"], { storedClosurePaths: stored })).toBe(true);
  });

  it("install, runner config and declared inputs are", () => {
    expect(relevant(["package.json"])).toBe(true);
    expect(relevant(["pnpm-lock.yaml"])).toBe(true);
    expect(relevant(["vitest.config.ts"])).toBe(true);
    expect(relevant(["packages/web/vite.config.mts"])).toBe(true);
    expect(relevant(["squeal.config.json"])).toBe(true);
    const policy: Policy = { ...DEFAULT_POLICY, inputs: ["fixtures/**"] };
    expect(relevant(["fixtures/data.json"], { policy })).toBe(true);
    const mapped: Policy = { ...DEFAULT_POLICY, inputs: { "test/**": ["data/*.csv"] } };
    expect(relevant(["data/rows.csv"], { policy: mapped })).toBe(true);
    expect(isRunnerConfigPath("docs/vitest.md" as RelativePath)).toBe(false);
  });

  // Spec 018 D35: each rule matched on its own, its `!` globs in order.
  it("declared inputs with ! globs wake per rule", () => {
    const policy: Policy = {
      ...DEFAULT_POLICY,
      inputs: {
        "test/all.test.ts": ["notes/keep.md"],
        "test/e2e/**": ["notes/**", "!notes/*.md"],
      },
    };
    expect(relevant(["notes/keep.md"], { policy })).toBe(true);
    expect(relevant(["notes/sub/a.md"], { policy })).toBe(true);
    expect(relevant(["notes/other.md"], { policy })).toBe(false);
  });

  it("with no closure index, any code file or an include glob's file is", () => {
    expect(relevant(["src/new.ts"], { hasClosureIndex: false })).toBe(true);
    expect(relevant(["lib/tool.py"], { hasClosureIndex: false })).toBe(true);
    expect(relevant(["src/new.ts"])).toBe(false);
    const policy: Policy = {
      ...DEFAULT_POLICY,
      pytest: [{ name: "py", args: [], env: {}, cwd: "py", include: ["tests/**/*.txt"] }],
    };
    expect(relevant(["py/tests/case.txt"], { hasClosureIndex: false, policy })).toBe(true);
  });

  /*
   * D14.4 as amended 2026-11-30 (row 026-62): a path the revision added is
   * in no closure yet, so the code and include test holds for it whatever
   * the closure index says; an edit to an existing code file outside every
   * closure still wakes nothing.
   */
  it("with a closure index, an added code file or include glob's file is", () => {
    expect(relevant(["src/x.ts"], {}, ["src/x.ts"])).toBe(true);
    expect(relevant(["test/x.test.ts"], {}, ["test/x.test.ts"])).toBe(true);
    expect(relevant(["src/a.ts", "src/x.ts"], {}, ["src/x.ts"])).toBe(true);
    const policy: Policy = {
      ...DEFAULT_POLICY,
      nodeTest: [{ name: "n", argv: [], env: {}, cwd: "pkg", include: ["checks/*.txt"] }],
    };
    expect(relevant(["pkg/checks/new.txt"], { policy }, ["pkg/checks/new.txt"])).toBe(true);
    expect(relevant(["pkg/checks/new.txt"], { policy })).toBe(false);
    expect(relevant(["src/old.ts"], {}, [])).toBe(false);
    expect(relevant(["docs/foo.md"], {}, ["docs/foo.md"])).toBe(false);
  });

  it("a setup or environment file the keys read is", () => {
    const isEnvironmentInput = (path: RelativePath) => path === "test/setup.ts";
    expect(relevant(["test/setup.ts"], { isEnvironmentInput })).toBe(true);
    expect(relevant(["test/other.ts"], { isEnvironmentInput })).toBe(false);
  });
});
