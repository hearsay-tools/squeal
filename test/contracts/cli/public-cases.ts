import { realpathSync } from "node:fs";
import { closeStores, ON, records, seeded } from "../../reach/store-fixture.js";
import { fakeRepo } from "../../status/helpers.js";
import { NOW } from "../../status/slow-tier-seed.js";
import { tempDir } from "../../store/helpers.js";
import type { CliCase } from "./cases.js";
import { codeMissingRecipe } from "./code-stores.js";

/** No git layout. Use the physical path on both sides, even with a symlinked TMPDIR. */
function outside(): string {
  return realpathSync(tempDir("squeal-public-"));
}

/** Two timed tests with overlapping closures, two edits and distinct coverage. */
function impact(): string {
  try {
    const { repo } = seeded(ON);
    records(repo);
    return repo.main;
  } finally {
    closeStores();
  }
}

export const PUBLIC_CASES: readonly CliCase[] = [
  // Vitest pins a synthetic version. A separate process reads package.json like the binary.
  { id: "version", argv: ["--version"], nowMs: NOW, recipe: outside, ownProcess: true },
  { id: "version-short", argv: ["-v"], nowMs: NOW, recipe: outside, ownProcess: true },
  { id: "help", argv: ["--help"], nowMs: NOW, recipe: outside },
  { id: "impact-json", argv: ["impact", "--json"], nowMs: NOW, recipe: impact },
  { id: "reach-json", argv: ["reach", "--json"], nowMs: NOW, recipe: impact, compareStderr: true },
  {
    id: "impact-named-page",
    argv: ["impact", "src/one.ts", "--offset", "1", "--limit=1", "--json"],
    nowMs: NOW,
    recipe: impact,
  },
  {
    id: "impact-group",
    argv: ["impact", "--group", "tests=commit", "--json"],
    nowMs: NOW,
    recipe: impact,
  },
  {
    id: "impact-no-store",
    argv: ["impact", "--json"],
    nowMs: NOW,
    recipe: () => fakeRepo().main,
  },
  // Even --repo includes host CPU and measured sampleMs. Compare its deterministic refusal
  // outside git and the repository-only lock listing, not two different live samples.
  {
    id: "ps-json-outside",
    argv: ["ps", "--json", "--repo"],
    nowMs: NOW,
    recipe: outside,
    compareStderr: true,
  },
  {
    id: "ps-locks-json",
    argv: ["ps", "--locks", "--repo", "--json"],
    nowMs: NOW,
    recipe: codeMissingRecipe,
  },
];
