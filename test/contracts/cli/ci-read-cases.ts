import { expect } from "vitest";
import { proofRepo } from "../../ci/proof-repo.js";
import { bundleOf, TESTS } from "../../ci/select-kit.js";
import { untouched } from "../../shared/remote.js";
import { NOW } from "../../status/slow-tier-seed.js";
import { deferCleanup } from "../../unit-cleanup.js";
import type { CliCase, CliFixture } from "./cases.js";

/** A local export covers both files. Only a.test.ts reads the changed source. */
function changed(path: string, report: object): CliFixture {
  const repo = proofRepo({
    "squeal.config.json": JSON.stringify({ ci: { proof: { ignore: ["docs/**", "src/**"] } } }),
    "a.test.ts": "a\n",
    "b.test.ts": "b\n",
    "src/a.ts": "one\n",
    "docs/note.md": "before\n",
  });
  deferCleanup(repo.cleanup);
  repo.commit({ [path]: "after\n" });
  repo.exportFile(
    "base.gz",
    repo.base,
    bundleOf(
      [{ project: "unit", patterns: TESTS }],
      [{ path: "a.test.ts", reads: ["src/a.ts"] }, { path: "b.test.ts" }],
    ),
  );
  const before = untouched(repo.root);
  return {
    cwd: repo.root,
    verify(cwd, result) {
      expect(untouched(cwd)).toBe(before);
      expect(JSON.parse(result.stdout.toString())).toMatchObject(report);
    },
  };
}

const proof = ["ci", "proof", "--against", "HEAD^", "--export", "base.gz", "--json", "--exit-code"];

export const CI_READ_CASES: readonly CliCase[] = [
  {
    id: "ci-proof-ignored",
    argv: proof,
    nowMs: NOW,
    recipe: () =>
      changed("docs/note.md", {
        proven: true,
        guardCoverage: "inputs+export",
        ignoredChangedPaths: ["docs/note.md"],
      }),
  },
  {
    id: "ci-proof-guarded",
    argv: proof,
    nowMs: NOW,
    recipe: () =>
      changed("src/a.ts", {
        proven: false,
        guardCoverage: "inputs+export",
        treeDiffPaths: ["src/a.ts"],
      }),
  },
  {
    id: "ci-select-json",
    argv: [
      "ci",
      "select",
      "--base",
      "HEAD^",
      "--export",
      "base.gz",
      "--format",
      "json",
      "--target-seconds",
      "60",
    ],
    nowMs: NOW,
    recipe: () =>
      changed("src/a.ts", {
        full: false,
        projects: [{ kept: ["b.test.ts"], selected: [{ path: "a.test.ts", reason: "closure" }] }],
      }),
  },
];
