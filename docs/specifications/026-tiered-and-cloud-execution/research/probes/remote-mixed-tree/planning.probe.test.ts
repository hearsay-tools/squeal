import { existsSync, readdirSync, rmSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import type { RunReport } from "../../../../../../src/core/types/runner.js";
import { REPORT } from "../../../../../../test/runner-host/fake-channel.js";
import { background, REF, setup } from "../../../../../../test/runner-host/remote/lane-fixture.js";

/*
 * Throwaway probe (research remote-mixed-tree-failures.md), E3d. Under
 * `planning: "remote"` (spec 026 D8.3) the proof's inputs are the closures
 * the remote host plans on the remote tree. A test file A whose closure is
 * the test files it walks (as version-sensitive.test.ts declares them)
 * fails when another worktree's hand-over removed test/c.test.ts there.
 * Planned there, the closure lacks c, the proof never looks at c, and the
 * failure is kept. Planned here, the closure holds c: the proof finds it
 * missing, resends it, and the retry passes.
 */

const A = REF;
const walk = (root: string) =>
  readdirSync(join(root, "test")).map((name) => `test/${name}`).sort();

async function twoRuns(planning: "local" | "remote") {
  let remoteRoot = "";
  let localRoot = "";
  let runs = 0;
  const s = await setup({
    whenLost: "not-run",
    planning,
    files: { "test/c.test.ts": "export {};\n" },
    // Each side plans from its own tree: the remote host walks the remote's test folder.
    closure: () => {
      const root = planning === "remote" ? remoteRoot : localRoot;
      return ["src/a.ts", ...(root === "" ? [] : walk(root))];
    },
    remoteRun: async (root) => {
      runs++;
      const files = (s.remoteRuns.at(-1) ?? "").split(",").map((path) => ({ project: "", path }));
      const missing = !existsSync(join(root, "test/c.test.ts"));
      const report: RunReport = {
        ...REPORT,
        completedFiles: files,
        fileErrors: missing
          ? [{ testFile: A, errors: [{ name: "Error", message: "an entry selects no test file: test/c.test.ts" }] }]
          : [],
      };
      return report;
    },
  });
  remoteRoot = s.remoteRoot;
  localRoot = s.root;
  // The other worktree's hand-over (D16.4) removed c before this tier was planned.
  rmSync(join(remoteRoot, "test/c.test.ts"), { force: true });
  const second = await s.lane.run([A], background());
  return { s, second, runs: () => runs };
}

describe("E3d: closures planned on the remote tree", () => {
  it("planned there: the missing file is no input, and A's false failure is kept", async () => {
    const { s, second } = await twoRuns("remote");
    console.log("E3d remote logs:", JSON.stringify(s.logs, null, 1));
    expect(second.fileErrors.map((e) => e.testFile.path)).toEqual([A.path]);
  });

  it("planned here: the proof finds the file missing, resends it, and the retry passes", async () => {
    const { s, second } = await twoRuns("local");
    console.log("E3d local logs:", JSON.stringify(s.logs, null, 1));
    expect(s.logs.some((l) => /tree differs at test\/c\.test\.ts/.test(l))).toBe(true);
    expect(second.fileErrors).toEqual([]);
  });
});
