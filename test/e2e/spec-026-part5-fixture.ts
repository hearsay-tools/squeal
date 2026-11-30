import { CODE_OFF } from "../helpers/policy.js";

/*
 * Spec 026 Part 5 (row 026-68), case 7: the shape of a real project's
 * `checks` that motivated the Stop case, mirrored on the scheduler fixture.
 * A browser end-to-end group of one Vitest glob at `manual`, one at a time,
 * and lint at `edit`; the default groups keep the other tests at `edit`, so
 * the policy keys without a request and the dormant listing is eligible
 * (D27.2). Results are looked up at start (`lookup-only`), and Stop asks
 * for no full or slow suite and waits for nothing.
 */

const CONFIG = {
  ...CODE_OFF,
  stop: {
    blockOnKnownFailures: false,
    requireFullSuite: false,
    requireSlowSuite: false,
    waitMs: 0,
  },
  baseline: { onStart: "lookup-only" },
  lint: { enabled: true, tools: ["oxlint"], include: ["src/**/*.ts"], exclude: [] },
  checks: [
    {
      name: "browser",
      description: "The browser end-to-end tests.",
      runner: "vitest",
      tests: ["test/browser/*.test.ts"],
      at: "manual",
      limits: { maxParallel: 1, maxWorkers: 1, priority: "low" },
    },
    { name: "lint", lint: true, at: "edit" },
  ],
};

/** The files case 7 adds to the fixture: the mirrored config and one browser test. */
export const STOP_MIRROR: Record<string, string> = {
  "squeal.config.json": `${JSON.stringify(CONFIG, null, 2)}\n`,
  "test/browser/page.test.ts": [
    'import { expect, it } from "vitest";',
    "",
    'it("opens the page", () => {',
    "  expect(1 + 1).toBe(2);",
    "});",
    "",
  ].join("\n"),
};
