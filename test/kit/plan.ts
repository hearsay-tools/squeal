import { JEST_MAJORS } from "../helpers/jest-env.js";
import { PYTHONS } from "../helpers/pytest-env.js";
import { forms, type Pack } from "./driver.js";
import { render } from "./fixture.js";
import { jestPack } from "./packs/jest.js";
import { nodePack } from "./packs/node-test.js";
import { pytestPack } from "./packs/pytest.js";
import { vitestPack } from "./packs/vitest.js";
import { SCENARIOS } from "./scenarios/index.js";

/** Portable, ordered fixture recipes. Bind the path prefixes only when planting a play. */
function matrix(key: string, base: Pack, env: Record<string, string> = {}, unset: string[] = []) {
  return forms(SCENARIOS, base).map(({ scenario, pack, variant }) => ({
    id: [key, scenario.name, variant].filter(Boolean).join("/"),
    pack: pack.name,
    scenario: scenario.name,
    variant: variant ?? null,
    known: pack.known?.[scenario.name] ?? null,
    env,
    unset,
    ...render(scenario, pack),
  }));
}

export function plans() {
  return [
    ...matrix("vitest", vitestPack("$REPO")),
    ...matrix("node-test", nodePack("$NODE")),
    ...JEST_MAJORS.flatMap((major) => matrix(`jest-${major}`, jestPack(major, `$JEST_${major}`))),
    ...PYTHONS.flatMap((version) => {
      const venv = `$VENV_${version}`;
      return matrix(
        `pytest-${version}`,
        pytestPack(`${venv}/bin/python`, {}, `${venv}/lib/python${version}/site-packages`),
        { PYTHONNOUSERSITE: "1" },
        ["PYTHONDONTWRITEBYTECODE"],
      );
    }),
  ];
}

export type Plan = ReturnType<typeof plans>[number];
