import { randomUUID } from "node:crypto";
import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  realpathSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import type { TestFileRef } from "../../../src/core/types/keys.js";
import type { NodeTestProject } from "../../../src/core/types/policy.js";
import { type NodeTestRunOptions, runNodeTest } from "../../../src/runners/node-test/run/run.js";
import { removeTree } from "../../helpers/remove-tree.js";

/**
 * Live runs of `runNodeTest` against the node:test fixtures under the Node
 * running this suite (spec 003 D5). The fixtures resolve tsx from the
 * repository's `node_modules`, so scratch projects go under the fixtures'
 * git-ignored `.tmp/`.
 */

const ROOT = realpathSync(resolve(import.meta.dirname, "../../fixtures/node-test"));
const SLOW = { timeout: 60_000 } as const;
const logs = mkdtempSync(join(tmpdir(), "squeal-node-test-run-"));
const scratch = join(ROOT, ".tmp", randomUUID());
afterAll(() => {
  rmSync(logs, { recursive: true, force: true });
  rmSync(scratch, { recursive: true, force: true });
});

const project = (name: string, cwd: string, argv: string[], more: Partial<NodeTestProject> = {}) =>
  ({ name, cwd, argv, env: {}, include: ["**/*.test.ts"], ...more }) as NodeTestProject;
const files = (p: NodeTestProject, ...paths: string[]): TestFileRef[] =>
  paths.map((path) => ({ project: p.name, path: `${p.cwd}/${path}` }));
const run = (
  options: Omit<NodeTestRunOptions, "root" | "logDir" | "timeoutMs"> & {
    timeoutMs?: number | null;
    logDir?: string;
  },
) => runNodeTest({ root: ROOT, logDir: join(logs, randomUUID()), timeoutMs: 30_000, ...options });
const names = (results: readonly { check: { fullName: string }; outcome: string }[]) =>
  results.map((r) => `${r.check.fullName}: ${r.outcome}`);

/**
 * The busy loop's run, file 0 of the tier in `logDir`, the file after it, and what says how the
 * loop ended: its exit, stderr and stdout, and its stream's last events, where the wrapper's
 * failure carries the test child's exit code and signal.
 */
function busyLoop(logDir: string) {
  const log = JSON.parse(readFileSync(join(logDir, "run.json"), "utf8")) as {
    files: { exit: unknown; completed: boolean; signalled: boolean }[];
  };
  const read = (name: string) =>
    existsSync(join(logDir, name)) ? readFileSync(join(logDir, name), "utf8") : "(none)";
  const events = read("events-0.ndjson").trim().split("\n").slice(-3);
  const [loop, next] = log.files;
  // Row 003-47: an exit 1 with empty stderr is node:test reporting a failure on stdout.
  const why = [
    JSON.stringify(loop?.exit),
    `stderr:\n${read("stderr-0.log")}`,
    `stdout:\n${read("stdout-0.log")}`,
    `last events:\n${events.map((e) => e.slice(0, 800)).join("\n")}`,
  ].join("\n");
  return { loop, next, why };
}

const edge = project("edge", "edge", ["--import", "tsx"]);

describe("runNodeTest", () => {
  it("runs each file in its own process and maps results and file-level errors", SLOW, async () => {
    const tier = files(edge, "test/pass.test.ts", "test/fail.test.ts", "test/syntax.test.ts");
    tier.push(...files(edge, "test/missing-import.test.ts", "test/duplicate.test.ts"));
    const logDir = join(logs, randomUUID());
    const { report } = await runNodeTest({
      root: ROOT,
      project: edge,
      files: tier,
      logDir,
      timeoutMs: 30_000,
    });
    expect(report).toMatchObject({ end: "completed", failure: null, completedFiles: tier });
    expect(names(report.results)).toEqual([
      "passes: pass",
      "passes beside the failure: pass",
      "fails: fail",
      "suite > same name: pass",
      "suite > same name (line 6): pass",
      "same name: pass",
      "same name (line 9): pass",
    ]);
    expect(report.fileErrors.map((e) => [e.testFile.path, e.errors.length])).toEqual([
      ["edge/test/syntax.test.ts", 1],
      ["edge/test/missing-import.test.ts", 1],
    ]);
    const [syntax, missing] = report.fileErrors.map((e) => e.errors[0]);
    expect(syntax?.message).toMatch(/edge\/test\/syntax\.test\.ts:3:14: ERROR: Unexpected "="/);
    expect(syntax?.location).toEqual({ path: "edge/test/syntax.test.ts", line: 3, column: 14 });
    expect(missing?.message).toMatch(/ERR_MODULE_NOT_FOUND.*edge\/src\/does-not-exist\.js/);
    expect(report.fileDurations?.map((d) => d.testFile)).toEqual(tier);
    for (const log of ["run.json", "events-0.ndjson", "stderr-2.log", "stdout-0.log"]) {
      expect(existsSync(join(logDir, log))).toBe(true);
    }
  });

  it("kills a busy loop at the deadline and keeps the file that finished", SLOW, async () => {
    const tier = files(edge, "test/busy-loop.test.ts", "test/pass.test.ts");
    const started = performance.now();
    const logDir = join(logs, randomUUID());
    const { report } = await run({ project: edge, files: tier, timeoutMs: 8_000, logDir });
    expect(performance.now() - started).toBeLessThan(8_000 + 2_000 + 5_000);
    expect(report.end).toBe("timed-out");
    // Row 011-99: on CI the loop's stream was once whole after the deadline, exit 1: `node
    // --test` handled its test child's death and wrote the summary. Row 011-432: the premise is
    // that the deadline signalled the loop, as `run.json` records; a stream whole only by the
    // signal is not completed (row 011-230), which `completedFiles` below shows.
    const { loop, why } = busyLoop(logDir);
    expect(loop?.signalled, `the deadline did not signal the busy loop: ${why}`).toBe(true);
    expect(report.failure).toMatch(/deadline of 8000 ms passed with 1 of 2 test files unfinished/);
    expect(report.completedFiles).toEqual(files(edge, "test/pass.test.ts"));
    expect(names(report.results)).toEqual(["passes: pass"]);
    // Review wave 1, N5: the busy loop's runner and test child, from the recorder's files, are gone.
    const pids = readdirSync(logDir)
      .map((name) => /^graph-0-(\d+)\.ndjson$/.exec(name)?.[1])
      .filter((pid) => pid !== undefined)
      .map(Number);
    expect(pids.length).toBeGreaterThan(0);
    // A killed group's test children are reparented to init and reaped by it, not by us,
    // so under load one can stay a zombie for a moment: wait for the pids to go.
    const alive = (pid: number) => {
      try {
        process.kill(pid, 0);
        return true;
      } catch {
        return false;
      }
    };
    for (let waited = 0; pids.some(alive) && waited < 5_000; waited += 50) {
      await new Promise((r) => setTimeout(r, 50));
    }
    for (const pid of pids) expect(() => process.kill(pid, 0)).toThrow(/ESRCH/);
  });

  // Task 001-421: the case means the queued file never starts. That holds only while the busy
  // loop still runs at the deadline; on CI it once ended before it, and `pass.test.ts` then
  // started and was killed. The premise is checked first and names the loop's exit, stderr and stdout.
  it("does not start files left in the queue when the deadline passes", SLOW, async () => {
    const tier = files(edge, "test/busy-loop.test.ts", "test/pass.test.ts");
    const logDir = join(logs, randomUUID());
    const { report } = await run({
      project: edge,
      files: tier,
      timeoutMs: 3_000,
      concurrency: 1,
      logDir,
    });
    const { loop, next: queued, why } = busyLoop(logDir);
    // Row 011-432: a stream made whole by the signal is still the loop running at the deadline.
    expect(loop?.signalled, `the busy loop ended before the deadline: ${why}`).toBe(true);
    expect(queued).toEqual({ ...queued, exit: null, completed: false });
    expect(existsSync(join(logDir, "stdout-1.log"))).toBe(false);
    expect(report).toMatchObject({ end: "timed-out", completedFiles: [], results: [] });
  });

  // Task 001-367, review 001-429 B2: a `squeal stop` stops the running file and starts no queued one.
  it("stops the running file on a stop's signal and starts none of the queue", SLOW, async () => {
    const tier = files(edge, "test/busy-loop.test.ts", "test/pass.test.ts");
    const logDir = join(logs, randomUUID());
    const stop = new AbortController();
    const running = run({
      project: edge,
      files: tier,
      concurrency: 1,
      logDir,
      signal: stop.signal,
    });
    for (let waited = 0; !existsSync(join(logDir, "stdout-0.log")); waited += 50) {
      if (waited > 20_000) throw new Error("the busy loop never started");
      await new Promise((r) => setTimeout(r, 50));
    }
    const stopped = performance.now();
    stop.abort();
    const { report } = await running;
    expect(performance.now() - stopped).toBeLessThan(2_000 + 5_000);
    expect(report).toMatchObject({ end: "completed", failure: null, completedFiles: [] });
    expect(existsSync(join(logDir, "stdout-1.log"))).toBe(false);
  });

  it("starts nothing under a stop's signal already aborted", async () => {
    const logDir = join(logs, randomUUID());
    const tier = files(edge, "test/pass.test.ts");
    const { report } = await run({
      project: edge,
      files: tier,
      logDir,
      signal: AbortSignal.abort(),
    });
    expect(report).toMatchObject({
      end: "completed",
      failure: null,
      completedFiles: [],
      results: [],
    });
    expect(existsSync(join(logDir, "stdout-0.log"))).toBe(false);
  });

  // Row 018-38: a run a runner host starts after its daemon died, the checkout removed since.
  it.each([
    { stop: "a stop's signal already aborted", signal: AbortSignal.abort() },
    { stop: "no stop", signal: undefined },
  ])(
    "makes and starts nothing once the checkout holding its store is gone, with $stop",
    async ({ signal }) => {
      const checkout = join(logs, randomUUID());
      const store = join(checkout, ".git", "squeal");
      mkdirSync(store, { recursive: true });
      rmSync(checkout, { recursive: true });
      const logDir = join(store, "runs", randomUUID(), "node-test", "edge");
      const { report } = await run({
        project: edge,
        files: files(edge, "test/pass.test.ts"),
        logDir,
        ...(signal === undefined ? {} : { signal }),
      });
      expect(report).toMatchObject({ end: "crashed", completedFiles: [], results: [] });
      expect(report.failure).toContain(logDir);
      expect(existsSync(checkout)).toBe(false);
    },
  );

  // Row 018-38: a runner host stops its run when its daemon dies; the checkout may be gone by then,
  // and with it the graphs of the file that completed, so the run reports nothing.
  it(
    "reports nothing of a run stopped after the checkout holding its store went, and makes nothing",
    SLOW,
    async () => {
      const checkout = join(logs, randomUUID());
      mkdirSync(join(checkout, ".git", "squeal"), { recursive: true });
      const logDir = join(checkout, ".git", "squeal", "runs", randomUUID(), "node-test", "edge");
      const stop = new AbortController();
      const tier = files(edge, "test/pass.test.ts", "test/busy-loop.test.ts");
      const running = run({
        project: edge,
        files: tier,
        concurrency: 1,
        logDir,
        signal: stop.signal,
      });
      for (let waited = 0; !existsSync(join(logDir, "stdout-1.log")); waited += 50) {
        if (waited > 20_000) throw new Error("the busy loop never started");
        await new Promise((r) => setTimeout(r, 50));
      }
      // The checkout goes in one step. A delete raced the run's own processes, which still add
      // files to the log folder as they start (ENOTEMPTY on Node 22 CI; row 011-336,
      // `research/enotempty-cleanup.md` finding 2); renamed away, they write outside it.
      const gone = join(logs, randomUUID());
      renameSync(checkout, gone);
      stop.abort();
      const { report } = await running;
      removeTree(gone);
      expect(report).toMatchObject({ end: "crashed", completedFiles: [], results: [] });
      expect(report.failure).toContain(logDir);
      expect(existsSync(checkout)).toBe(false);
    },
  );

  it("is crashed when a process dies before any wrapper completed", SLOW, async () => {
    mkdirSync(scratch, { recursive: true });
    const dies = join(scratch, "node-that-dies");
    writeFileSync(dies, "#!/bin/sh\nkill -KILL $$\n");
    chmodSync(dies, 0o755);
    const p = project("edge", "edge", ["--import", "tsx"], { node: dies });
    const { report } = await run({ project: p, files: files(p, "test/pass.test.ts") });
    expect(report).toMatchObject({ end: "crashed", completedFiles: [], results: [] });
    expect(report.failure).toMatch(/edge\/test\/pass\.test\.ts \(signal SIGKILL\)/);
  });

  it("leaves a file whose process died out of a run that completed the others", SLOW, async () => {
    mkdirSync(scratch, { recursive: true });
    const picky = join(scratch, "node-that-dies-on-pass");
    const exec = `exec ${JSON.stringify(process.execPath)} "$@"`;
    writeFileSync(picky, `#!/bin/sh\ncase "$*" in *pass.test.ts*) kill -KILL $$;; esac\n${exec}\n`);
    chmodSync(picky, 0o755);
    const p = project("edge", "edge", ["--import", "tsx"], { node: picky });
    const tier = files(p, "test/pass.test.ts", "test/fail.test.ts");
    const { report } = await run({ project: p, files: tier });
    expect(report.end).toBe("completed");
    expect(report.completedFiles).toEqual(files(p, "test/fail.test.ts"));
    expect(report.results.map((r) => r.check.testPath)).not.toContain("edge/test/pass.test.ts");
    expect(report.failure).toMatch(
      /without a complete report for edge\/test\/pass\.test\.ts \(signal SIGKILL\)/,
    );
  });

  it("is crashed with the reason when the project's Node cannot start", async () => {
    const p = project("edge", "edge", [], { node: join(scratch, "no-such-node") });
    const { report } = await run({ project: p, files: files(p, "test/pass.test.ts") });
    expect(report.end).toBe("crashed");
    expect(report.failure).toMatch(/cannot run .*no-such-node: spawn .* ENOENT/);
  });

  it("passes argv, cwd, env and the preload to the child", SLOW, async () => {
    const dir = join(scratch, "markers");
    mkdirSync(join(dir, "pkg/test"), { recursive: true });
    mkdirSync(join(dir, "lib"), { recursive: true });
    writeFileSync(join(dir, "lib/dep.mjs"), 'export const marker = () => "preloaded";\n');
    writeFileSync(
      join(dir, "preload.mjs"),
      'import { marker } from "./lib/dep.mjs";\nglobalThis.squealMarker = marker();\n',
    );
    writeFileSync(join(dir, "pkg/value.ts"), "export const value: number = 1;\n");
    writeFileSync(
      join(dir, "pkg/test/markers.test.ts"),
      [
        'import { basename } from "node:path";',
        'import { test } from "node:test";',
        'import { value } from "../value.ts";',
        'test("cwd " + basename(process.cwd()), () => {});',
        'test("argv " + process.execArgv.includes("--no-deprecation"), () => {});',
        'test("env " + process.env.MARK + " " + process.env.BASE, () => {});',
        'test("preload " + (globalThis as { squealMarker?: string }).squealMarker, () => {});',
        'test("value " + value, () => {});',
        "",
      ].join("\n"),
    );
    const cwd = `.tmp/${scratch.split("/").pop()}/markers/pkg`;
    const p = project(
      "markers",
      cwd,
      ["--import", "../preload.mjs", "--no-deprecation", "--import", "tsx"],
      {
        env: { MARK: "project" },
      },
    );
    const env = { ...process.env, MARK: "daemon", BASE: "daemon", NODE_TEST_CONTEXT: "child-v8" };
    const { report, observed } = await run({
      project: p,
      files: files(p, "test/markers.test.ts"),
      env,
    });
    expect(names(report.results)).toEqual([
      "cwd pkg: pass",
      "argv true: pass",
      "env project daemon: pass",
      "preload preloaded: pass",
      "value 1: pass",
    ]);
    expect(observed).toEqual([
      {
        testFile: { project: "markers", path: `${cwd}/test/markers.test.ts` },
        paths: [`${cwd}/test/markers.test.ts`, `${cwd}/value.ts`],
        preloadPaths: [
          `${cwd.replace(/\/pkg$/, "")}/lib/dep.mjs`,
          `${cwd.replace(/\/pkg$/, "")}/preload.mjs`,
        ],
        direct: [],
        written: [],
        outside: [],
      },
    ]);
  });

  it(
    "observes the reference closure through the workspace package, preload apart",
    SLOW,
    async () => {
      const demo = project("demo", "reference/packages/demo", [
        "--import",
        "../../scripts/preload.mjs",
        "--import",
        "tsx",
      ]);
      const { observed } = await run({
        project: demo,
        files: files(demo, "test/unit/title.test.ts"),
      });
      expect(observed).toEqual([
        {
          testFile: { project: "demo", path: "reference/packages/demo/test/unit/title.test.ts" },
          paths: [
            "reference/packages/demo/src/title.ts",
            "reference/packages/demo/test/unit/title.test.ts",
            "reference/packages/util/src/index.ts",
          ],
          preloadPaths: ["reference/scripts/lib/marker.mjs", "reference/scripts/preload.mjs"],
          direct: [],
          written: [],
          outside: [],
        },
      ]);
    },
  );

  it("names the same checks with the same outcomes on a second run", SLOW, async () => {
    const streams = project("streams", "streams", ["--import", "tsx"]);
    const tier = files(streams, "outcomes.test.ts");
    const [first, second] = await Promise.all([
      run({ project: streams, files: tier }),
      run({ project: streams, files: tier }),
    ]);
    expect(names(first.report.results)).toContain("parent: pass");
    expect(names(first.report.results)).toContain("suite > skipped: skip");
    expect(names(first.report.results)).toContain("same (line 32): pass");
    expect(names(second.report.results)).toEqual(names(first.report.results));
  });

  it("reports an empty tier as completed without starting anything", async () => {
    const { report } = await run({ project: edge, files: [] });
    expect(report).toMatchObject({ end: "completed", completedFiles: [], results: [] });
  });
});
