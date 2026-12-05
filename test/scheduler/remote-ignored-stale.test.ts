import { execFileSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, expect, it } from "vitest";
import { coreEnvironmentInputs } from "../../src/core/keys/environment.js";
import type { RemoteHost } from "../../src/core/runner-host/remote/connect.js";
import { withRemoteLane } from "../../src/core/runner-host/remote/lane.js";
import { blobsAt } from "../../src/core/runner-host/remote/lane-compare.js";
import type { RemoteRunOptions } from "../../src/core/runner-host/remote/tree-wire.js";
import type { AbsolutePath } from "../../src/core/types/common.js";
import type { CoreEnvironmentInputs, TestFileRef } from "../../src/core/types/keys.js";
import type { RunnerAdapter, RunOptions, RunReport } from "../../src/core/types/runner.js";
import { RUN_MISSING } from "../helpers/baseline.js";
import { claimRepo, fileName, side } from "./claims-fixture.js";

/*
 * Review 0.1.760 S1 (row 026-107, spec 026 D8.5): through the real
 * scheduler and its store, a file whose git-ignored local input is never
 * synced runs here and passes; after the ignored bytes change here, that
 * PASS is not current before the file runs again, then the new result is.
 * Its sibling's result is the remote's. Closure and observed inputs alike.
 * Under `environmentMode: "remote-key"` (D10) the rows are keyed to the
 * remote's machine and the run here is stored under this machine's key, as
 * review 0.1.620 B1 settled for any run here: the old PASS never counts as
 * current, and neither does the new one.
 */

const VERSION = "0.0.0-test";
const IGNORED = "dist/build.js";
const F0 = fileName(0);
const F1 = fileName(1);
const CORE = coreEnvironmentInputs({
  squealVersion: VERSION,
  installedDependencies: "",
  allowlist: [],
});

const put = (root: string, path: string, text: string) => {
  mkdirSync(dirname(join(root, path)), { recursive: true });
  writeFileSync(join(root, path), text);
};

/** A host over `remoteRoot` on `core`, whose runs `onRun` answers. */
function hostOver(
  remoteRoot: string,
  adapter: RunnerAdapter,
  core: CoreEnvironmentInputs,
  onRun: (files: readonly TestFileRef[]) => RunReport,
): RemoteHost {
  return {
    adapter: {
      ...adapter,
      run: async (files, options) => {
        const expected = (options as RunOptions & RemoteRunOptions).expected ?? {};
        const report = onRun(files);
        // As the tree host's: the proof covers the expected paths and those the run observed.
        const seen = (report.observed ?? []).flatMap((o) => o.paths);
        const proof = await blobsAt(remoteRoot, [...new Set([...Object.keys(expected), ...seen])]);
        return { ...report, proof } as RunReport;
      },
    },
    node: core.nodeVersion,
    coreEnvironment: async () => core,
    blobs: async (paths) => blobsAt(remoteRoot, paths),
    admit: async (ask) => ({ grant: ask.want }),
    install: async () => ({ ran: false, command: null }),
  };
}

/** As this tree's: no lockfile nor installed dependencies on either side. */
const SAME: CoreEnvironmentInputs = { ...CORE, installedDependencies: "none" };
/** Spec 026 D10: another machine, its results keyed to its own environment. */
const OTHER: CoreEnvironmentInputs = { ...SAME, platform: "freebsd", arch: "riscv64" };

describe("a local ignored-input PASS goes stale when the ignored bytes change (review 0.1.760 S1)", () => {
  const cases = [
    ["closure", "match-local"],
    ["observed", "match-local"],
    ["closure", "remote-key"],
  ] as const;
  for (const [mode, environmentMode] of cases) {
    // Under remote-key F0's row is keyed to the remote's machine and its run here is stored under
    // this machine's key (review 0.1.620 B1), so it never counts as a current pass there.
    const currents = environmentMode === "remote-key" ? [F1] : [F0, F1];
    it(`${mode} input, ${environmentMode}: not current after the edit, then run here again`, {
      timeout: 60_000,
    }, async () => {
      const { main } = claimRepo(2, { ".gitignore": "dist/\n" });
      put(main, IGNORED, "built 1\n");
      const remoteRoot = join(dirname(main), "remote");
      execFileSync("git", ["clone", "-q", main, remoteRoot]);
      const local = side(main, { count: 2, policy: RUN_MISSING });
      const runner = local.runner;
      const runHere = runner.run.bind(runner);
      /** The test files with a current passing test result. */
      const current = () =>
        local.store.knownStates
          .list(local.worktreeId)
          .filter(
            (k) => k.check.kind === "test" && k.outcome === "pass" && k.validity === "current",
          )
          .map((k) => k.check.testPath)
          .sort();
      const ownEnvironment = runner.environment.bind(runner);
      const reads = (file: TestFileRef) => (file.path === F0 ? [IGNORED] : []);
      const seen = (files: readonly TestFileRef[]) =>
        files.map((testFile) => ({ testFile, paths: reads(testFile), directories: [] }));
      const closure = async (testFile: TestFileRef) => ({
        testFile,
        paths: [testFile.path, ...(mode === "closure" ? reads(testFile) : [])],
      });
      const said: string[] = [];
      const ran = { here: [] as string[], there: [] as string[] };
      const withObserved = (report: RunReport, files: readonly TestFileRef[]): RunReport =>
        mode === "observed" ? { ...report, observed: seen(files) } : report;
      const here: RunnerAdapter = {
        ...runner,
        name: runner.name,
        adapterVersion: runner.adapterVersion,
        traits: runner.traits,
        environment: ownEnvironment,
        testFiles: () => runner.testFiles(),
        closure,
        run: async (files) => {
          ran.here.push(...files.map((f) => f.path));
          return withObserved(await runHere(files), files);
        },
      };
      const lane = withRemoteLane({
        target: "box",
        whenLost: "not-run",
        lanes: ["background"],
        environmentMode,
        ...(environmentMode === "remote-key" ? { planning: "remote" as const } : {}),
        awaitConnect: true,
        root: main as AbsolutePath,
        version: VERSION,
        local: here,
        connect: async () =>
          hostOver(remoteRoot, here, environmentMode === "remote-key" ? OTHER : SAME, (files) => {
            ran.there.push(...files.map((f) => f.path));
            return withObserved(
              {
                end: "completed",
                durationMs: 1,
                completedFiles: [...files],
                results: files.map((file) => ({
                  check: { kind: "test", project: "", testPath: file.path, fullName: "passes" },
                  outcome: "pass",
                  durationMs: 1,
                  location: null,
                  errors: [],
                })),
                fileErrors: [],
                failure: null,
              },
              files,
            );
          }),
        allowlist: () => [],
        status: (line) => said.push(line),
        log: (line) => said.push(line),
      });
      // The scheduler's runner is the lane: its environment keys the rows (D10), its run places them.
      Object.assign(runner, {
        environment: () => lane.environment(),
        closure,
        run: (files: readonly TestFileRef[], options: RunOptions) => lane.run(files, options),
      });
      try {
        await local.scheduler.start();
        await local.quiet();
        // F0 ran here on the local build, placed there by D8.5; F1's result is the remote's. A first
        // observation of the ignored path may run F0 once more to confirm it (growth).
        const first = ran.here.length;
        expect(first).toBeGreaterThan(0);
        expect(new Set(ran.here)).toEqual(new Set([F0]));
        expect(ran.there).toContain(F1);
        expect(said).toContain(
          `remote box: ran 1 files here whose git-ignored inputs are not synced to remote: ${IGNORED}`,
        );
        expect(local.phase(F0)).toBeNull();
        expect(current()).toEqual(currents);
        const before = local.keyOf(F0);

        // The ignored bytes change here: before F0 runs again, its PASS is not current.
        runner.hold();
        put(main, IGNORED, "built 2\n");
        await local.batch(IGNORED);
        expect(local.keyOf(F0)).not.toBe(before);
        expect(local.phase(F0)).not.toBeNull();
        expect(current()).toEqual([F1]);

        runner.release();
        await local.quiet();
        expect(ran.here).toEqual([...Array(first + 1)].map(() => F0));
        expect(local.phase(F0)).toBeNull();
        expect(current()).toEqual(currents);
      } finally {
        await lane.close();
      }
    });
  }
});
