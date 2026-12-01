import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { createTreeHost } from "../../../src/core/runner-host/remote/tree-host.js";
import {
  packFiles,
  type TreeEntry,
  treeBlob,
} from "../../../src/core/runner-host/remote/tree-wire.js";
import type { RunReport } from "../../../src/core/types/runner.js";
import { REPORT } from "../fake-channel.js";
import { background, REF, setup } from "./lane-fixture.js";

/*
 * Spec 026 row 026-96 (remote-tree-owner.md): probes E3a to E3d from
 * `remote-mixed-tree-failures.md` with the foreign writer attaching as another
 * worktree inside A's first remote run. Each run is dropped when its tree was
 * taken, nothing of it is kept, the lane reconnects (taking the tree back),
 * and the second run on A's restored tree produces the report.
 */

const A = REF;
const B = { project: "", path: "test/b.test.ts" };
const OURS = "export const a = 1;\n";
const FOREIGN = 'export { a } from "./session-rows/io.js";\n';
const DEFAULT_TEST_A = "import '../src/a';\n";
const DEFAULT_CONFIG = "export default {};\n";

const entry = (path: string, text: string): TreeEntry => ({
  path,
  blob: treeBlob(Buffer.from(text)),
});

/** Attaches a second worktree ("other") to `remoteRoot`, writing its files as a real connect does. */
async function attachOther(remoteRoot: string, files: Record<string, string>): Promise<void> {
  const other = createTreeHost(remoteRoot, () => {});
  const entries = Object.entries(files).map(([path, text]) => entry(path, text));
  const { missing } = await other.tree(entries, { worktreeId: "other" });
  const sent = missing.map((path) => ({
    entry: entry(path, files[path] as string),
    bytes: Buffer.from(files[path] as string),
  }));
  if (sent.length > 0) await other.write({ ...(await packFiles(sent)), removed: [] });
}

const failed = (
  files: readonly { project: string; path: string }[],
  why: string,
  which: string,
): RunReport => ({
  ...REPORT,
  completedFiles: [...files],
  fileErrors: files
    .filter((f) => f.path === which)
    .map((testFile) => ({
      testFile,
      errors: [{ name: "Error", message: why, stack: null, location: null, diff: null }],
    })),
});

const closure = (file: { path: string }) =>
  file.path === B.path ? [B.path] : ["src/a.ts", A.path];

describe("remote lane when another worktree takes the tree during a run (row 026-96)", () => {
  it("E3a: drops a build failure caused by another worktree's foreign file and passes on reconnect", async () => {
    let taken = false;
    const s = await setup({
      whenLost: "not-run",
      planning: "local",
      closure,
      files: { "test/b.test.ts": "export {};\n" },
      remoteRun: async (root) => {
        const files = (s.remoteRuns.at(-1) ?? "").split(",").map((path) => ({ project: "", path }));
        if (!taken) {
          taken = true;
          await attachOther(root, {
            "src/a.ts": FOREIGN,
            "test/a.test.ts": DEFAULT_TEST_A,
            "test/b.test.ts": "export {};\n",
            "vitest.config.ts": DEFAULT_CONFIG,
          });
        }
        const text = readFileSync(join(root, "src/a.ts"), "utf8");
        if (text.includes("session-rows")) {
          return failed(
            files,
            'Build failed with 1 error: src/a.ts: Could not resolve "./session-rows/io.js"',
            B.path,
          );
        }
        return { ...REPORT, completedFiles: files };
      },
    });
    const report = await s.lane.run([A, B], background());
    expect(report.end).toBe("completed");
    expect(report.fileErrors).toEqual([]);
    expect(report.completedFiles).toEqual([A, B]);
    expect(s.connects).toHaveLength(2);
    expect(s.remoteRuns).toHaveLength(2);
  });

  it("E3b: drops a failure even when our bytes are written back before the proof reads", async () => {
    let taken = false;
    const s = await setup({
      whenLost: "not-run",
      planning: "local",
      closure,
      files: { "test/b.test.ts": "export {};\n" },
      remoteRun: async (root) => {
        const files = (s.remoteRuns.at(-1) ?? "").split(",").map((path) => ({ project: "", path }));
        let seen = readFileSync(join(root, "src/a.ts"), "utf8");
        if (!taken) {
          taken = true;
          await attachOther(root, {
            "src/a.ts": FOREIGN,
            "test/a.test.ts": DEFAULT_TEST_A,
            "test/b.test.ts": "export {};\n",
            "vitest.config.ts": DEFAULT_CONFIG,
          });
          seen = readFileSync(join(root, "src/a.ts"), "utf8");
          // Our bytes land back on disk before the after-run blob proof reads them.
          writeFileSync(join(root, "src/a.ts"), OURS);
        }
        if (seen.includes("session-rows")) {
          return failed(files, `A read: ${seen.trim()}`, A.path);
        }
        return { ...REPORT, completedFiles: files };
      },
    });
    const report = await s.lane.run([A, B], background());
    expect(report.end).toBe("completed");
    expect(report.fileErrors).toEqual([]);
    expect(report.completedFiles).toEqual([A, B]);
    expect(s.connects).toHaveLength(2);
    expect(s.remoteRuns).toHaveLength(2);
  });

  it("E3c: drops a failure from a file the foreign hand-over removed and restores it on reconnect", async () => {
    let taken = false;
    const s = await setup({
      whenLost: "not-run",
      planning: "local",
      closure,
      files: { "test/b.test.ts": "export {};\n", "test/c.test.ts": "export {};\n" },
      remoteRun: async (root) => {
        const files = (s.remoteRuns.at(-1) ?? "").split(",").map((path) => ({ project: "", path }));
        if (!taken) {
          taken = true;
          // Other worktree lacks test/c.test.ts, so its hand-over sweeps test/c.test.ts.
          await attachOther(root, {
            "src/a.ts": OURS,
            "test/a.test.ts": DEFAULT_TEST_A,
            "test/b.test.ts": "export {};\n",
            "vitest.config.ts": DEFAULT_CONFIG,
          });
        }
        if (!existsSync(join(root, "test/c.test.ts"))) {
          return failed(files, "an entry selects no test file: test/c.test.ts", B.path);
        }
        return { ...REPORT, completedFiles: files };
      },
    });
    const report = await s.lane.run([A, B], background());
    expect(report.end).toBe("completed");
    expect(report.fileErrors).toEqual([]);
    expect(report.completedFiles).toEqual([A, B]);
    expect(s.connects).toHaveLength(2);
    expect(s.remoteRuns).toHaveLength(2);
  });

  it("E3d: drops a failure under remote planning and passes after reconnecting", async () => {
    let taken = false;
    let remoteRoot = "";
    const walk = (root: string) =>
      readdirSync(join(root, "test"))
        .map((name) => `test/${name}`)
        .sort();
    const s = await setup({
      whenLost: "not-run",
      planning: "remote",
      files: { "test/c.test.ts": "export {};\n" },
      closure: () => ["src/a.ts", ...(remoteRoot === "" ? [] : walk(remoteRoot))],
      remoteRun: async (root) => {
        const files = (s.remoteRuns.at(-1) ?? "").split(",").map((path) => ({ project: "", path }));
        if (!taken) {
          taken = true;
          await attachOther(root, {
            "src/a.ts": OURS,
            "test/a.test.ts": DEFAULT_TEST_A,
            "vitest.config.ts": DEFAULT_CONFIG,
          });
        }
        if (!existsSync(join(root, "test/c.test.ts"))) {
          return failed(files, "an entry selects no test file: test/c.test.ts", A.path);
        }
        return { ...REPORT, completedFiles: files };
      },
    });
    remoteRoot = s.remoteRoot;
    const report = await s.lane.run([A], background());
    expect(report.end).toBe("completed");
    expect(report.fileErrors).toEqual([]);
    expect(report.completedFiles).toEqual([A]);
    expect(s.connects).toHaveLength(2);
    expect(s.remoteRuns).toHaveLength(2);
  });

  it("reports remote-lost naming another worktree when not-run reconnect is unreachable", async () => {
    let taken = false;
    let refuseReconnect = false;
    const s = await setup({
      whenLost: "not-run",
      planning: "local",
      closure,
      files: { "test/b.test.ts": "export {};\n" },
      unreachable: () => refuseReconnect,
      remoteRun: async (root) => {
        const files = (s.remoteRuns.at(-1) ?? "").split(",").map((path) => ({ project: "", path }));
        if (!taken) {
          taken = true;
          refuseReconnect = true;
          await attachOther(root, {
            "src/a.ts": FOREIGN,
            "test/a.test.ts": DEFAULT_TEST_A,
            "test/b.test.ts": "export {};\n",
            "vitest.config.ts": DEFAULT_CONFIG,
          });
        }
        return failed(files, "foreign failure", B.path);
      },
    });
    const report = await s.lane.run([A, B], background());
    expect(report.end).toBe("crashed");
    expect(report.fileErrors).toEqual([]);
    expect(report.completedFiles).toEqual([]);
    expect(report.notRun).toMatchObject({
      kind: "remote-lost",
      remote: "box",
      whenLost: "not-run",
      why: expect.stringContaining("another worktree"),
    });
    expect(s.connects).toHaveLength(2);
    expect(s.remoteRuns).toHaveLength(1);
  });

  it("runs the files locally under whenLost local when another worktree takes the tree", async () => {
    let taken = false;
    const s = await setup({
      whenLost: "local",
      planning: "local",
      closure,
      files: { "test/b.test.ts": "export {};\n" },
      remoteRun: async (root) => {
        const files = (s.remoteRuns.at(-1) ?? "").split(",").map((path) => ({ project: "", path }));
        if (!taken) {
          taken = true;
          await attachOther(root, {
            "src/a.ts": FOREIGN,
            "test/a.test.ts": DEFAULT_TEST_A,
            "test/b.test.ts": "export {};\n",
            "vitest.config.ts": DEFAULT_CONFIG,
          });
        }
        return failed(files, "foreign failure", B.path);
      },
    });
    const report = await s.lane.run([A, B], background());
    expect(report.end).toBe("completed");
    expect(report.fileErrors).toEqual([]);
    expect(report.completedFiles).toEqual([A, B]);
    expect(s.localFiles).toEqual(["test/a.test.ts,test/b.test.ts"]);
    expect(s.remoteRuns).toHaveLength(1);
  });
});
