import { spawnSync } from "node:child_process";
import { createRequire } from "node:module";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { tempDir } from "../../hash/git-repo.js";
import type { ContractLine } from "./line.js";

/*
 * Row 018-109 (review 0.1.803-r4 N6): `ci record`'s end hashing in a child
 * (`hashInChild`, `endpoints-child.ts`) whose relaunch executable does not
 * exist rejects once, with `ENOENT`, and no second error from the same
 * child ends the process. `test/ci/endpoints-child-start-entry.ts` runs it
 * in a process with no `uncaughtException` handler and prints the
 * rejections' codes after 500 ms.
 */

const TSX = pathToFileURL(createRequire(import.meta.url).resolve("tsx")).href;
const START = fileURLToPath(new URL("../../ci/endpoints-child-start-entry.ts", import.meta.url));

/** The relaunch path, relative to a fresh empty directory that is also the root. */
const MISSING = "missing-squeal";

export async function endChildLine(): Promise<ContractLine> {
  const { path: root, cleanup } = tempDir("squeal-contract-ci-end-");
  try {
    const run = spawnSync(process.execPath, ["--import", TSX, START, join(root, MISSING), root], {
      encoding: "utf8",
      timeout: 30_000,
    });
    return {
      kind: "end-child-start",
      name: "relaunch-missing",
      input: { relaunch: MISSING },
      output: { stdout: run.stdout, status: run.status, stderr: run.stderr },
    };
  } finally {
    cleanup();
  }
}
