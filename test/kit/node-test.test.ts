import { mkdtempSync, realpathSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import { forms, play } from "./driver.js";
import { nodeTest as PACK } from "./packs/node-test.js";
import { plans } from "./plan.js";
import { SCENARIOS } from "./scenarios/index.js";
import { accepted, describePlayed } from "./verdicts.js";

/* Spec 016 D1: every kit scenario through node:test's pack. */

describe("the kit on node:test (spec 016 D1)", () => {
  const scratch = realpathSync(mkdtempSync(join(tmpdir(), "squeal-kit-node-test-")));
  afterAll(() => rmSync(scratch, { recursive: true, force: true }));

  const cases = forms(SCENARIOS, PACK).map((form) => ({
    ...form,
    title: `${form.scenario.name}${form.variant === undefined ? "" : ` (${form.variant})`}: ${form.scenario.title}`,
  }));
  it.each(cases)("$title", { timeout: 120_000 }, async ({ scenario, pack }) => {
    const played = await play(scenario, pack, scratch);
    expect(accepted(played.verdict), describePlayed(played)).toBe(true);
  });
});

it("exports every project preload and the slow variant", () => {
  const all = plans();
  const project = (id: string) => all.find((p) => p.id === id)?.policy.nodeTest?.[0];
  expect(project("node-test/K5")?.argv).toEqual(["--import", "./src/setup.mjs"]);
  expect(project("node-test/K5/--require")?.argv).toEqual(["--require", "./src/setup.cjs"]);
  expect(project("node-test/K5/quoted NODE_OPTIONS")?.env).toEqual({
    NODE_OPTIONS: '"--require" ./src/setup.cjs',
  });
  expect(project("node-test/K10/slow")?.slow).toBe(true);
});
