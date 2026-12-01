import { readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import type { RunReport } from "../../../../../../src/core/types/runner.js";
import { REPORT } from "../../../../../../test/runner-host/fake-channel.js";
import { background, REF, setup } from "../../../../../../test/runner-host/remote/lane-fixture.js";

/*
 * Throwaway probe (research remote-mixed-tree-failures.md). A remote lane
 * over a real proxy and tree host in this process (the tests' lane fixture).
 * In each run "another worktree" writes into the same remote tree, as two
 * worktrees of one repository do on one Agent37 machine (one tree per
 * repository, spec 026 D16.1). The question: which failures caused by
 * those foreign bytes does the per-file blob proof (lane-proof.ts) keep?
 *
 * A = test/a.test.ts, closure src/a.ts + itself (the fixture's default).
 * B = test/b.test.ts, closure itself only: like connect-process.test.ts,
 * it builds a bundle whose inputs are no import of the test file.
 */

const A = REF;
const B = { project: "", path: "test/b.test.ts" };
const OURS = "export const a = 1;\n";
const FOREIGN = 'export { a } from "./session-rows/io.js";\n';

const failed = (files: readonly { project: string; path: string }[], why: string, which: string): RunReport => ({
  ...REPORT,
  completedFiles: [...files],
  fileErrors: files
    .filter((f) => f.path === which)
    .map((testFile) => ({ testFile, errors: [{ name: "Error", message: why }] })),
});
const errorsOf = (report: RunReport) => report.fileErrors.map((e) => e.testFile.path).sort();
const closure = (file: { path: string }) => (file.path === B.path ? [B.path] : ["src/a.ts", A.path]);

describe("the per-file proof when another worktree writes the shared remote tree", () => {
  it("keeps B's build failure: the foreign file is in A's closure only, and a failed build observes nothing", async () => {
    const s = await setup({
      whenLost: "not-run",
      closure,
      files: { "test/b.test.ts": "export {};\n" },
      remoteRun: async (root, _hang, _options) => {
        const files = (s.remoteRuns.at(-1) ?? "").split(",").map((path) => ({ project: "", path }));
        // The other worktree's sync lands now and stays: its src/a.ts imports a folder this one has not.
        writeFileSync(join(root, "src/a.ts"), FOREIGN);
        // B's bundle build reads src/a.ts and fails; no metafile, so no observed inputs.
        return failed(files, 'Build failed with 1 error: src/a.ts: Could not resolve "./session-rows/io.js"', B.path);
      },
    });
    const report = await s.lane.run([A, B], background());
    // A holds src/a.ts: tainted, resent, still foreign after the resend: refused.
    expect(s.logs.some((l) => /tree differs at src\/a\.ts; sending again/.test(l))).toBe(true);
    // B was proven in the first attempt and kept, with the foreign build's error.
    expect(errorsOf(report)).toEqual([B.path]);
    expect(report.fileErrors[0]?.errors[0]?.message).toMatch(/session-rows/);
    console.log("E3a logs:", JSON.stringify(s.logs, null, 1));
    console.log("E3a remote runs:", JSON.stringify(s.remoteRuns));
  });

  it("keeps A's failure when the foreign bytes are gone again before the proof reads the tree (two instants)", async () => {
    const s = await setup({
      whenLost: "not-run",
      closure,
      files: { "test/b.test.ts": "export {};\n" },
      remoteRun: async (root) => {
        const files = (s.remoteRuns.at(-1) ?? "").split(",").map((path) => ({ project: "", path }));
        // The other worktree writes; A reads the foreign bytes; this worktree's sync (or the
        // other's next one) writes this worktree's bytes back before the run ends.
        writeFileSync(join(root, "src/a.ts"), FOREIGN);
        const seen = readFileSync(join(root, "src/a.ts"), "utf8");
        writeFileSync(join(root, "src/a.ts"), OURS);
        return failed(files, `A read: ${seen.trim()}`, A.path);
      },
    });
    const report = await s.lane.run([A, B], background());
    expect(s.logs.filter((l) => /sending again/.test(l))).toEqual([]);
    expect(errorsOf(report)).toEqual([A.path]);
    console.log("E3b logs:", JSON.stringify(s.logs, null, 1));
  });

  it("keeps B's failure when a test file B lists is missing there and no closure of the run names it", async () => {
    const s = await setup({
      whenLost: "not-run",
      closure,
      files: { "test/b.test.ts": "export {};\n", "test/c.test.ts": "export {};\n" },
      remoteRun: async (root) => {
        const files = (s.remoteRuns.at(-1) ?? "").split(",").map((path) => ({ project: "", path }));
        // The other worktree's hand-over removed a file its own tree lacks (D16.4).
        rmSync(join(root, "test/c.test.ts"), { force: true });
        // B walks test/ (like version-sensitive.test.ts) and misses c.
        return failed(files, "an entry selects no test file: test/c.test.ts", B.path);
      },
    });
    const report = await s.lane.run([A, B], background());
    expect(errorsOf(report)).toEqual([B.path]);
    console.log("E3c logs:", JSON.stringify(s.logs, null, 1));
  });
});
