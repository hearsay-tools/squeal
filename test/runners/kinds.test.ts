import { describe, expect, it } from "vitest";
import { CHECK_RUNNERS } from "../../src/core/daemon/check-groups.js";
import { DEFAULT_POLICY, type Policy } from "../../src/core/types/policy.js";
import {
  KINDS,
  kindOfProject,
  listedKinds,
  projectsOf,
  RUNNER_KINDS,
  type RunnerKind,
} from "../../src/core/types/runner-kinds.js";
import type { RunnerTraits } from "../../src/core/types/runner-traits.js";
import { DESCRIPTIONS } from "../../src/runners/descriptions.js";
import { jestTraits } from "../../src/runners/jest/traits.js";
import { nodeTestTraits } from "../../src/runners/node-test/traits.js";
import { pytestTraits } from "../../src/runners/pytest/traits.js";
import { vitestTraits } from "../../src/runners/vitest/traits.js";

/*
 * Card 10 (row 011-448): the runner-kind table's facts stay aligned with each
 * runner's `describe.ts`, traits, and `CHECK_RUNNERS`, and its readers cover
 * policies with all four kinds.
 */

const TRAITS: Record<RunnerKind, () => RunnerTraits> = {
  vitest: () => vitestTraits(),
  "node-test": () => nodeTestTraits(),
  pytest: () => pytestTraits(),
  jest: () => jestTraits(),
};

const ALL_FOUR_POLICY: Policy = {
  ...DEFAULT_POLICY,
  nodeTest: [{ name: "node-proj", include: ["node/*.test.mjs"], exclude: [], argv: [], env: {} }],
  pytest: [{ name: "py-proj", include: ["tests/test_*.py"], exclude: [], args: [], env: {} }],
  jest: [
    {
      name: "jest-proj",
      config: "jest.config.js",
      include: [],
      exclude: [],
      args: [],
      env: {},
    },
  ],
};

describe("runner-kinds table", () => {
  it("lists every key of RUNNER_KINDS in KINDS", () => {
    expect([...KINDS]).toEqual(Object.keys(RUNNER_KINDS));
  });

  it("matches each kind's display name to its describe.ts", () => {
    expect(DESCRIPTIONS.map((d) => d.runner)).toEqual([...KINDS]);
    for (const kind of KINDS) {
      const description = DESCRIPTIONS.find((d) => d.runner === kind);
      expect(description?.name).toBe(RUNNER_KINDS[kind].name);
    }
  });

  it("matches each kind's focuses flag to its traits", () => {
    const file = { project: "p", path: "a.test.ts" };
    for (const kind of KINDS) {
      expect(RUNNER_KINDS[kind].focuses).toBe(TRAITS[kind]().focuses(file));
    }
  });

  it("matches CHECK_RUNNERS to the grouped kinds' config keys", () => {
    const groupedKeys = KINDS.filter((kind) => RUNNER_KINDS[kind].grouped).map(
      (kind) => RUNNER_KINDS[kind].key,
    );
    expect([...CHECK_RUNNERS]).toEqual(groupedKeys);
  });

  it("identifies each project's runner kind with Vitest as fallback", () => {
    expect(kindOfProject(ALL_FOUR_POLICY, "node-proj")).toBe("node-test");
    expect(kindOfProject(ALL_FOUR_POLICY, "py-proj")).toBe("pytest");
    expect(kindOfProject(ALL_FOUR_POLICY, "jest-proj")).toBe("jest");
    expect(kindOfProject(ALL_FOUR_POLICY, "default")).toBe("vitest");
    expect(kindOfProject(ALL_FOUR_POLICY, "vitest-proj")).toBe("vitest");
    expect(kindOfProject({ nodeTest: [], pytest: [] }, "anything")).toBe("vitest");
  });

  it("lists configured non-Vitest kinds in KINDS order", () => {
    expect(listedKinds(DEFAULT_POLICY)).toEqual([]);
    expect(listedKinds(ALL_FOUR_POLICY)).toEqual(["node-test", "pytest", "jest"]);
    expect(
      listedKinds({
        ...DEFAULT_POLICY,
        jest: ALL_FOUR_POLICY.jest,
        nodeTest: ALL_FOUR_POLICY.nodeTest,
      }),
    ).toEqual(["node-test", "jest"]);
    expect(listedKinds({ nodeTest: [], pytest: ALL_FOUR_POLICY.pytest })).toEqual(["pytest"]);
  });

  it("returns the policy project list for each listed kind", () => {
    expect(projectsOf(ALL_FOUR_POLICY, "node-test")).toBe(ALL_FOUR_POLICY.nodeTest);
    expect(projectsOf(ALL_FOUR_POLICY, "pytest")).toBe(ALL_FOUR_POLICY.pytest);
    expect(projectsOf(ALL_FOUR_POLICY, "jest")).toBe(ALL_FOUR_POLICY.jest);
  });
});
