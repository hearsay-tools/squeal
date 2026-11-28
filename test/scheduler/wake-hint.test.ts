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
    ...given,
  };
}

const relevant = (paths: string[], given?: Partial<WakeHintSources>) =>
  anyTestRelevant(paths as RelativePath[], sources(given));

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
});
