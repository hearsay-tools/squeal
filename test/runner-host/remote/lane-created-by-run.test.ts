import { existsSync, mkdirSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, expect, it } from "vitest";
import type { RemoteRunReply } from "../../../src/core/runner-host/remote/tree-wire.js";
import type { TestFileRef } from "../../../src/core/types/keys.js";
import type { RunOptions, RunReport } from "../../../src/core/types/runner.js";
import { REPORT } from "../fake-channel.js";
import { background, REF, setup } from "./lane-fixture.js";

/*
 * Row 026-113 (spec 026 D28.3 as amended 2026-12-07): a remote run of a file
 * whose runtime files are declared `createdByRun` checks them on the remote
 * tree at its end, not on local disk. The host answers the paths it left
 * unmade (`RemoteRunReply.unmadeRuntime`), and the lane carries each
 * completed file's own check in `RunReport.remoteRuntimeUnmade`, failing
 * closed when a host asked does not answer. Over a real proxy and tree host
 * in this process.
 */

const A = REF;
const B: TestFileRef = { project: "", path: "test/b.test.ts" };
const DATA = ".runtime/descriptor.json";
const IGNORED = ".gitignore";

const put = (root: string, path: string, text: string) => {
  mkdirSync(dirname(join(root, path)), { recursive: true });
  writeFileSync(join(root, path), text);
};

/** Each file reads `DATA`, made by the run. */
const created = () => [DATA];

/** What the remote leaves at `DATA` at a run's end. */
const ENDINGS = {
  "a regular file": (root: string) => put(root, DATA, "{}\n"),
  missing: (root: string) => rmSync(join(root, DATA), { force: true, recursive: true }),
  "a directory": (root: string) => mkdirSync(join(root, DATA), { recursive: true }),
  "a symlink to a regular file": (root: string) => {
    put(root, ".runtime/target.json", "{}\n");
    symlinkSync(join(root, ".runtime/target.json"), join(root, DATA));
  },
} as const;

/** The options each remote run reached the adapter with. */
function remoteOptions() {
  const seen: RunOptions[] = [];
  return {
    seen,
    run:
      (end: (root: string) => void) =>
      async (root: string, _hang: () => void, options: RunOptions): Promise<RunReport> => {
        seen.push(options);
        end(root);
        return { ...REPORT, completedFiles: [A] };
      },
  };
}

describe("a remote run checks its createdByRun runtime files on the remote (row 026-113)", () => {
  it("names nothing unmade when the remote run made the file, though it is not here", async () => {
    const options = remoteOptions();
    const s = await setup({
      files: { [IGNORED]: ".runtime/\n" },
      createdByRun: created,
      remoteRun: options.run(ENDINGS["a regular file"]),
    });
    const report = await s.lane.run([A], background());
    expect(existsSync(join(s.root, DATA)), "absent here").toBe(false);
    expect(report.completedFiles).toEqual([A]);
    expect(report.remoteRuntimeUnmade).toEqual([{ testFile: A, paths: [] }]);
    expect(s.remoteRuns).toEqual([A.path]);
    expect(s.localRuns).toEqual([]);
    expect(s.logs.filter((line) => /refused|sending again/.test(line))).toEqual([]);
    // The host takes the paths for its own check: the runner there never sees them.
    expect(options.seen).toHaveLength(1);
    expect(options.seen[0]).not.toHaveProperty("createdByRun");
    expect(report).not.toHaveProperty("unmadeRuntime");
  });

  it.each(["missing", "a directory", "a symlink to a regular file"] as const)(
    "names the file unmade when the remote run left it %s, though it is a regular file here",
    async (ending) => {
      const s = await setup({
        files: { [IGNORED]: ".runtime/\n" },
        createdByRun: created,
        remoteRun: remoteOptions().run(ENDINGS[ending]),
      });
      put(s.root, DATA, "{}\n");
      const report = await s.lane.run([A], background());
      expect(report.completedFiles).toEqual([A]);
      expect(report.remoteRuntimeUnmade).toEqual([{ testFile: A, paths: [DATA] }]);
      expect(s.localRuns).toEqual([]);
    },
  );

  it("fails closed, every asked path unmade, when the host's reply has no check", async () => {
    const s = await setup({
      files: { [IGNORED]: ".runtime/\n" },
      createdByRun: created,
      remoteRun: remoteOptions().run(ENDINGS["a regular file"]),
      remoteReply: (reply) => {
        const { unmadeRuntime: _unmade, ...rest } = reply as RunReport & RemoteRunReply;
        return rest as RunReport;
      },
    });
    const report = await s.lane.run([A], background());
    expect(report.remoteRuntimeUnmade).toEqual([{ testFile: A, paths: [DATA] }]);
  });

  it("asks nothing and carries no check for a file with no createdByRun runtime file", async () => {
    const options = remoteOptions();
    const s = await setup({
      createdByRun: () => [],
      remoteRun: options.run(() => {}),
      remoteReply: (reply) => {
        expect(reply).not.toHaveProperty("unmadeRuntime");
        return reply;
      },
    });
    const report = await s.lane.run([A], background());
    expect(report.completedFiles).toEqual([A]);
    expect(report).not.toHaveProperty("remoteRuntimeUnmade");
  });

  it("gives each file of one run its own paths", async () => {
    const OTHER = ".runtime/other.json";
    const s = await setup({
      files: { [IGNORED]: ".runtime/\n", "test/b.test.ts": "import '../src/a';\n" },
      createdByRun: (file) => (file.path === A.path ? [OTHER, DATA] : [DATA]),
      remoteRun: async (root) => {
        put(root, DATA, "{}\n");
        return { ...REPORT, completedFiles: [A, B] };
      },
    });
    const report = await s.lane.run([A, B], background());
    expect(s.remoteRuns).toEqual([`${A.path},${B.path}`]);
    expect(report.remoteRuntimeUnmade).toEqual([
      { testFile: A, paths: [OTHER] },
      { testFile: B, paths: [] },
    ]);
  });

  it("gives a file sent again its retry's check, not the first attempt's", async () => {
    let runs = 0;
    const s = await setup({
      files: {
        [IGNORED]: ".runtime/\n",
        "src/b.ts": "export const b = 1;\n",
        "test/b.test.ts": "import '../src/b';\n",
      },
      closure: (file) =>
        file.path === B.path ? ["src/b.ts", "test/b.test.ts"] : ["src/a.ts", "test/a.test.ts"],
      createdByRun: created,
      remoteRun: async (root) => {
        runs += 1;
        // The first run rewrites B's input there, so B is sent again; only the second makes DATA.
        if (runs === 1) put(root, "src/b.ts", "export const b = 2;\n");
        else put(root, DATA, "{}\n");
        const files = runs === 1 ? [A, B] : [B];
        return { ...REPORT, completedFiles: files };
      },
    });
    const report = await s.lane.run([A, B], background());
    expect(s.remoteRuns).toEqual([`${A.path},${B.path}`, B.path]);
    expect([...report.completedFiles].sort((x, y) => x.path.localeCompare(y.path))).toEqual([A, B]);
    expect(report.remoteRuntimeUnmade).toEqual([
      { testFile: A, paths: [DATA] },
      { testFile: B, paths: [] },
    ]);
  });

  it("carries no check for a file that falls back here", async () => {
    const s = await setup({
      whenLost: "local",
      files: {
        [IGNORED]: ".runtime/\ndist/\n",
        "test/b.test.ts": "import '../dist/x.js';\n",
      },
      before: (root) => put(root, "dist/x.js", "export {};\n"),
      closure: (file) =>
        file.path === B.path ? ["dist/x.js", "test/b.test.ts"] : ["src/a.ts", "test/a.test.ts"],
      createdByRun: created,
      remoteRun: async (root) => {
        put(root, DATA, "{}\n");
        return { ...REPORT, completedFiles: [A, B] };
      },
    });
    const report = await s.lane.run([A, B], background());
    expect(s.localFiles).toEqual([B.path]);
    expect(report.remoteRuntimeUnmade).toEqual([{ testFile: A, paths: [] }]);
  });
});
