import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { COMMAND_LINE_PATH_BYTES, commandLineBytes } from "../../../../src/core/fs/command-line.js";
import type { AbsolutePath, RelativePath } from "../../../../src/core/types/common.js";
import { type JestInstall, resolveJest } from "../../../../src/runners/jest/resolve.js";
import { runJest } from "../../../../src/runners/jest/run/index.js";
import { installJest } from "../../../helpers/jest-env.js";

/*
 * Row 018-111: Jest's `--runTestsByPath` took every file of a batch by its
 * absolute path, and a large `batchSize` put a tier on one command line.
 * Five files whose absolute paths take about 3.9 KB each, at a batch size
 * of 10: four fit `COMMAND_LINE_PATH_BYTES`, the fifth starts a second
 * Jest process, and the tier completes all five as one tier.
 */

const scratch = realpathSync(mkdtempSync(join(tmpdir(), "squeal-jest-long-")));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const CONFIG = `module.exports = { testEnvironment: "node", testMatch: ["<rootDir>/t/**/*.test.js"] };\n`;

/** A relative path of about `bytes` bytes, in folders of 200, ending at `name`. */
function deep(bytes: number, name: string): string {
  const folders = Math.floor((bytes - name.length) / 201);
  return [...Array.from({ length: folders }, (_, i) => `${i}`.padEnd(200, "d")), name].join("/");
}

describe("runJest past one command line's paths (row 018-111)", () => {
  let install: JestInstall;
  let root = "" as AbsolutePath;
  beforeAll(() => {
    const installed = installJest(30);
    const resolved = resolveJest("fixture", installed as AbsolutePath, installed as AbsolutePath);
    if (!resolved.ok) throw new Error(resolved.note);
    install = resolved.install;
    root = join(scratch, "p") as AbsolutePath;
    mkdirSync(root);
    writeFileSync(join(root, "jest.config.js"), CONFIG);
    symlinkSync(join(installed, "node_modules"), join(root, "node_modules"));
  }, 240_000);

  it("splits the tier at the bound and completes every file", async () => {
    const paths = Array.from(
      { length: 5 },
      (_, i) => `t/${deep(3_900 - root.length, `f${i}.test.js`)}`,
    );
    for (const path of paths) {
      mkdirSync(dirname(join(root, path)), { recursive: true });
      writeFileSync(join(root, path), `test("ok ${path.length}", () => { expect(1).toBe(1); });\n`);
    }
    const absolute = paths.map((path) => commandLineBytes(join(root, path)));
    expect(absolute.slice(0, 4).reduce((a, b) => a + b)).toBeLessThanOrEqual(
      COMMAND_LINE_PATH_BYTES,
    );
    expect(absolute.reduce((a, b) => a + b)).toBeGreaterThan(COMMAND_LINE_PATH_BYTES);
    const logDir = join(root, ".squeal-log", "run") as AbsolutePath;
    const { report } = await runJest({
      root,
      install,
      project: {
        name: "long",
        config: "jest.config.js",
        include: [],
        exclude: [],
        args: [],
        env: {},
      },
      files: paths.map((path) => ({ project: "long", path: path as RelativePath })),
      logDir,
      timeoutMs: 60_000,
      cacheDir: join(scratch, "cache") as AbsolutePath,
      observeRuntimePath: null,
      batchSize: 10,
    });
    expect(report.end).toBe("completed");
    expect(report.failure).toBeNull();
    expect(report.completedFiles.map((f) => f.path).sort()).toEqual([...paths].sort());
    expect(report.results.map((r) => r.outcome)).toEqual(["pass", "pass", "pass", "pass", "pass"]);
    const log = JSON.parse(readFileSync(join(logDir, "run.json"), "utf8")) as {
      batches: { files: string[] }[];
    };
    expect(log.batches.map((b) => b.files.length)).toEqual([4, 1]);
  }, 120_000);
});
