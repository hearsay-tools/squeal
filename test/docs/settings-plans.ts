/**
 * Row 005-168: the seeds and placeholders the discovery needs for the two
 * loaders. These are inputs to probe with, not the list of settings: every
 * key comes from what the loader's leaves read. A seed must be accepted as it
 * is, or the discovery reports it; an unmarked map in a seed would read its
 * keys as settings, so every map goes through `mapOf`.
 */
import type { SlotPolicy } from "../../src/core/types/policy.js";
import { type DiscoveryPlan, mapOf } from "./settings-discovery.js";

/**
 * `pytest[].slots` looks its keys up in a table (`policy-pytest.ts`
 * `SLOT_FIELDS`), which a proxy does not see. The compiler holds this list to
 * `SlotPolicy`, and the table `satisfies` the same type.
 */
const SLOT_KEYS = { toxParallelEnv: true, max: true } satisfies Record<keyof SlotPolicy, true>;

export function repositoryPlan(shape: object): DiscoveryPlan {
  return {
    shape,
    seeds: {
      checks: [
        [
          {
            name: "unit",
            at: "edit",
            runner: "vitest",
            tests: ["test/**/*.test.ts"],
            limits: { deferUnderLoad: {} },
          },
        ],
        [{ name: "style", at: "commit", lint: true }],
      ],
      nodeTest: [
        [{ name: "unit", include: ["test/**/*.test.js"], prepare: { command: ["npm", "test"] } }],
      ],
      pytest: [[{ name: "py", include: ["tests/test_*.py"], slots: {} }]],
      jest: [[{ name: "web", config: "jest.config.js" }]],
      runtimeFiles: [[{ project: "unit", tests: ["test/a.test.ts"], paths: ["tmp/state.json"] }]],
      containers: [mapOf({ node: { image: "node:22" } })],
      "requires.commands": [mapOf({ "*": [{ command: "git" }] })],
    },
    placeholders: { containers: "<name>", "requires.commands": "<glob>" },
    typed: { "pytest[].slots": Object.keys(SLOT_KEYS) },
  };
}

export function hostPlan(shape: object): DiscoveryPlan {
  return {
    shape,
    seeds: { "capacity.projects": [mapOf({ "/repo": { slots: 2 } })] },
    placeholders: { "capacity.projects": "<path>" },
    typed: {},
  };
}
