import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { fakeRepo } from "../../status/helpers.js";
import { NOW } from "../../status/slow-tier-seed.js";
import type { CliCase } from "./cases.js";

/*
 * Row 005-164 (spec 019 D6) for spec 032 D13, rust-parity row 032-56:
 * `squeal checks` with `checks` groups squeal.config.json gave and the
 * loader left out. With none accepted, the defaults under the rejected
 * groups; with accepted siblings, those under them. No store: the listing
 * is the config's alone. `../../cli/checks-config.test.ts` holds the
 * absent, empty and malformed files. Row 005-174 adds a rejected
 * `runner: "jest"`, for rust-parity row 032-256.
 */

const UNIT = { name: "unit", runner: "vitest", tests: ["test/unit/**"], at: "edit" };
const ON_DEMAND = { name: "e2e", runner: "vitest", tests: ["test/e2e/**"], at: "on-demand" };
const NO_PROJECT = { name: "py", runner: "pytest", project: "nope", at: "stop" };
/** Row 005-174 (019 D6): the runner the loader rejects with a pointer to the top-level `jest` list. */
const JEST = { name: "unit-jest", runner: "jest", tests: ["jest/**"], at: "edit" };

/** A repository with `checks` in squeal.config.json and no store. */
function checksRecipe(checks: readonly unknown[]): () => string {
  return () => {
    const repo = fakeRepo();
    writeFileSync(join(repo.main, "squeal.config.json"), JSON.stringify({ checks }));
    return repo.main;
  };
}

export const CHECKS_CASES: readonly CliCase[] = [
  {
    id: "checks-rejected-only",
    argv: ["checks"],
    nowMs: NOW,
    recipe: checksRecipe([ON_DEMAND, 7]),
  },
  {
    id: "checks-rejected-mixed",
    argv: ["checks"],
    nowMs: NOW,
    recipe: checksRecipe([UNIT, ON_DEMAND, NO_PROJECT]),
  },
  {
    id: "checks-rejected-jest",
    argv: ["checks"],
    nowMs: NOW,
    recipe: checksRecipe([UNIT, JEST]),
  },
];
