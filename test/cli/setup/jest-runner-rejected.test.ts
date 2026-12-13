import { afterEach, describe, expect, it } from "vitest";
import { main } from "../../../src/cli/main.js";
import { CHECK_RUNNERS } from "../../../src/core/daemon/check-groups.js";
import { JEST_RUNNER_HINT } from "../../../src/core/daemon/policy-checks.js";
import { capture, cleanupFixtures, json, squealShaped } from "./fixture.js";

/*
 * Row 005-174 (spec 019 D6): `squeal setup --check --json` carries the
 * loader's problem for a rejected `checks[].runner: "jest"`, with its
 * pointer to the top-level `jest` project list, under `config.problems`.
 * Another runner keeps the plain problem; the accepted sibling is unchanged.
 */

afterEach(cleanupFixtures);

const ONE_OF = `must be one of ${CHECK_RUNNERS.map((r) => `"${r}"`).join(", ")}`;
const UNIT = { name: "unit", runner: "vitest", tests: ["test/unit/**"], at: "edit" };

async function problems(runner: string): Promise<string[]> {
  const group = { name: "unit-jest", runner, tests: ["jest/**"], at: "edit" };
  const root = squealShaped({ "squeal.config.json": json({ checks: [UNIT, group] }) });
  const { io, out } = capture(root);
  await main(["setup", "--check", "--json"], io);
  const plan = JSON.parse(out.stdout) as { config: { problems: string[] } };
  return plan.config.problems;
}

describe("squeal setup --check --json on a rejected Jest runner (row 005-174)", () => {
  it("points to the top-level jest project list", async () => {
    expect(await problems("jest")).toEqual([
      `"checks[1].runner" ${ONE_OF}; ${JEST_RUNNER_HINT}, got "jest"; group "unit-jest" is left out`,
    ]);
  });

  it("gives another runner the problem without the hint", async () => {
    expect(await problems("mocha")).toEqual([
      `"checks[1].runner" ${ONE_OF}, got "mocha"; group "unit-jest" is left out`,
    ]);
  });
});
