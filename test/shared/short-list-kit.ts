import { expect } from "vitest";
import { KEY_FORMAT_VERSION } from "../../src/core/keys/key-format.js";
import { exportResults } from "../../src/core/store/transfer.js";
import { encodeBundle } from "../../src/core/store/transfer-bundle.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import { claimRepo, fileName, side } from "../scheduler/claims-fixture.js";
import { COUNT } from "./daemon-kit.js";
import { CI } from "./dormant-import-kit.js";
import { publish } from "./reader-kit.js";
import { git } from "./remote.js";

/*
 * Rows 018-79 and 018-86: a CI run whose test files each declare `READ`,
 * so a list here that lacks it refuses the re-key until it is complete.
 * What the tests of a worktree re-keying its held import on a list change
 * share.
 */

/** Each test file declares `fixtures/**`; a short list lacks `READ`. */
export const READ = "fixtures/read.md";
export const INPUTS = { inputs: ["fixtures/**"] };

/** The `count` test files of the run. */
export function filesOf(count = COUNT): TestFileRef[] {
  return Array.from({ length: count }, (_, i) => ({ project: "", path: fileName(i) }));
}

/** CI's run of `count` files at C, which each declare `READ`, its export published on `remote`: C. */
export async function shortListRun(remote: string, count = COUNT): Promise<string> {
  const { main: root } = claimRepo(count, {
    [READ]: "read\n",
    "squeal.config.json": JSON.stringify(INPUTS),
  });
  const ci = side(root, { count, policy: INPUTS });
  ci.runner.environment = CI;
  await ci.scheduler.start();
  await ci.scheduler.requestFullSuite();
  await ci.quiet();
  const commit = git(root, ["rev-parse", "HEAD"]);
  const { bundle } = exportResults(ci.store, ci.worktreeId, {
    squealVersion: "0.0.0-test",
    keyFormat: KEY_FORMAT_VERSION,
    commit,
    dirty: false,
    createdAt: 1_762_000_000_000,
    source: { kind: "local" },
  });
  expect(bundle.testFiles.map((f) => f.closure?.paths)).toEqual(
    filesOf(count).map((f) => [READ, f.path]),
  );
  git(root, ["remote", "add", "origin", remote]);
  git(root, ["push", "-q", "origin", "main"]);
  await publish(root, commit, encodeBundle(bundle));
  return commit;
}
