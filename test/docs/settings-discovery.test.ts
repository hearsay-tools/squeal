/**
 * Row 005-168: the discovery fails closed. A setting added to a loader's
 * entries is found without a list to update; a probe the loader stops
 * accepting, a map with no placeholder or a nested entry no seed reaches is a
 * problem, not a shorter list. The real leaves are used where one fits.
 */
import { describe, expect, it } from "vitest";
import { checkGroups } from "../../src/core/daemon/policy-checks.js";
import { containerTargets } from "../../src/core/daemon/policy-containers.js";
import { pytestProjects } from "../../src/core/daemon/policy-pytest.js";
import { compareSettings, parseSettings } from "./settings-catalog.js";
import {
  type DiscoveryPlan,
  discoverSettings,
  type LeafRule,
  mapOf,
} from "./settings-discovery.js";

const checks: LeafRule = checkGroups;
const GROUP_SEED = [{ name: "unit", at: "edit", runner: "vitest", limits: { deferUnderLoad: {} } }];

function plan(more: Partial<DiscoveryPlan>): DiscoveryPlan {
  return { shape: {}, seeds: {}, placeholders: {}, typed: {}, ...more };
}

/** The `checks` leaf, which also reads `extra` on each entry, as a new key would. */
const withExtra: LeafRule = (v) => {
  if (Array.isArray(v)) for (const entry of v) void (entry as { extra?: unknown }).extra;
  return checks(v);
};

describe("the discovery", () => {
  it("reads a fixed shape's keys and a structured leaf's entries", () => {
    const found = discoverSettings(
      plan({ shape: { a: { b: () => null }, checks }, seeds: { checks: [GROUP_SEED] } }),
    );
    expect(found.problems).toEqual([]);
    expect(found.names).toEqual(
      expect.arrayContaining(["a.b", "checks", "checks[].tests", "checks[].limits.priority"]),
    );
    expect(found.names).toContain("checks[].limits.deferUnderLoad.maxDeferMs");
  });

  it("finds a key added to an entry, which the file then misses", () => {
    const found = discoverSettings(
      plan({ shape: { checks: withExtra }, seeds: { checks: [GROUP_SEED] } }),
    );
    expect(found.problems).toEqual([]);
    expect(found.names).toContain("checks[].extra");
    const entries = [{ name: "checks", description: "Groups.", default: "[]" }];
    expect(compareSettings("reference/x.json", entries, found.names, new Map())).toContain(
      'reference/x.json: missing "checks[].extra"; add an entry for it',
    );
  });

  it("names a seed the loader no longer accepts, as when a key becomes required", () => {
    const required: LeafRule = (v) =>
      Array.isArray(v) && v.every((entry) => (entry as { extra?: unknown }).extra !== undefined)
        ? checks(v)
        : "an array of check groups with extra";
    const found = discoverSettings(
      plan({ shape: { checks: required }, seeds: { checks: [GROUP_SEED] } }),
    );
    expect(found.problems).toContain(
      `checks: the seed ${JSON.stringify(GROUP_SEED)} is rejected; fix the seed`,
    );
  });

  it("names an entry no seed makes acceptable, so its later keys are not missed silently", () => {
    const found = discoverSettings(plan({ shape: { checks } }));
    expect(found.problems).toContain(
      'checks[].runner: no probe or seed gave "checks[]" a value the loader accepts; add a seed',
    );
  });

  it("names a map whose entries have keys but no placeholder", () => {
    const seeds = { containers: [mapOf({ node: { image: "node:22" } })] };
    const found = discoverSettings(plan({ shape: { containers: containerTargets }, seeds }));
    expect(found.problems).toContain(
      "containers.<?>.image: a key read under a map with no placeholder; name it in the plan",
    );
    const named = discoverSettings(
      plan({
        shape: { containers: containerTargets },
        seeds,
        placeholders: { containers: "<name>" },
      }),
    );
    expect(named.problems).toEqual([]);
    expect(named.names).toContain("containers.<name>.workdir");
  });

  it("checks typed keys against the loader", () => {
    const pytest: LeafRule = (v) => pytestProjects(v, "pytest");
    const seeds = { pytest: [[{ name: "py", include: ["t_*.py"], slots: {} }]] };
    const found = discoverSettings(
      plan({ shape: { pytest }, seeds, typed: { "pytest[].slots": ["max", "gone"] } }),
    );
    expect(found.names).toContain("pytest[].slots.max");
    expect(found.problems).toEqual([
      "pytest[].slots.gone: typed, but the loader takes no value for it",
    ]);
  });

  it("names a leaf that throws on a probe", () => {
    const found = discoverSettings(
      plan({
        shape: {
          x: () => {
            throw new Error("boom");
          },
        },
      }),
    );
    expect(found.problems[0]).toBe("x: the leaf threw on a probe: boom");
  });
});

describe("a settings file that cannot be read fails closed", () => {
  const good = { name: "stop.waitMs", description: "Milliseconds `Stop` waits.", default: "0" };
  const errorsOf = (value: unknown): readonly string[] => {
    const parsed = parseSettings(typeof value === "string" ? value : JSON.stringify(value));
    return "errors" in parsed ? parsed.errors : [];
  };

  it("parses a well-formed file", () => {
    expect(parseSettings(JSON.stringify([good]))).toEqual({ entries: [good] });
  });

  it.each([
    ["not JSON", "{", /^not valid JSON/],
    ["a map", { "stop.waitMs": good }, /^must be a non-empty JSON array/],
    ["an empty array", [], /^must be a non-empty JSON array/],
    ["an unknown key", [{ ...good, type: "number" }], /^\[0\] has unknown key "type"$/],
    ["a missing default", [{ name: "a", description: "b" }], /^\[0\]\.default must be a non-empty/],
    ["two lines", [{ ...good, description: "a\nb" }], /^\[0\]\.description must be one line$/],
    ["a repeated name", [good, good], /^\[1\]\.name repeats "stop.waitMs"$/],
    ["a name in backticks", [{ ...good, name: "`a`" }], /^\[0\]\.name must be a plain path/],
    ["a default in backticks", [{ ...good, default: "`0`" }], /^\[0\]\.default must be plain/],
    ["a table", [{ ...good, description: "a | b" }], /^\[0\]\.description has a table pipe$/],
    ["a link", [{ ...good, description: "see [docs](x)" }], /^\[0\]\.description has a link$/],
    ["HTML", [{ ...good, description: "a <br> b" }], /^\[0\]\.description has HTML$/],
    ["a heading", [{ ...good, description: "# Title" }], /^\[0\]\.description is a heading$/],
    ["an open code span", [{ ...good, description: "a `b" }], /unclosed code span$/],
  ])("refuses %s", (_case, value, error) => {
    const errors = errorsOf(value);
    expect(errors).toHaveLength(1);
    expect(errors[0]).toMatch(error);
  });

  it("allows a pipe or a tag inside inline code", () => {
    const description = "Use `a | b` or `<name>`.";
    expect(errorsOf([{ ...good, description }])).toEqual([]);
  });
});
