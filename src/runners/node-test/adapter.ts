import { realpathSync, statSync } from "node:fs";
import { relative, sep } from "node:path";
import type { AbsolutePath, RelativePath } from "../../core/types/common.js";
import type { NodeTestProject, PolicyInputs } from "../../core/types/policy.js";
import type { InvalidatedPath, RunnerAdapter } from "../../core/types/runner.js";
import { projectEnvironment } from "./adapter-environment.js";
import { projectCwd } from "./adapter-files.js";
import { openProject, type ProjectContext, unavailable } from "./adapter-project.js";
import type { NodeTestCoverage } from "./coverage.js";
import type { NodeTestRunOptions } from "./run/run.js";
import { nodeTestTraits } from "./traits.js";
import { NODE_TEST_ADAPTER_VERSION } from "./version.js";

export { NODE_TEST_ADAPTER_VERSION };

export interface NodeTestAdapterOptions {
  /** The worktree root. */
  readonly root: AbsolutePath;
  /**
   * Problem notes: a missing Node or `cwd`, a graph that cannot be built, an
   * unrecognized loader, incomplete closures, a failed observation write.
   * A note with a `topic` replaces that topic's earlier ones in status.
   */
  readonly note?: (text: string, topic?: string) => void;
  /**
   * Processes at once, read per run: policy `runner.tierSize`. Default every
   * file of the tier; a slow lane's run always starts every file (task 004-37).
   */
  readonly concurrency?: () => number;
  /**
   * Policy `inputs`, read per run: a test file they declare inputs for is not
   * named in the note on runs that loaded nothing (task 001-365). Default none.
   */
  readonly inputs?: () => PolicyInputs;
  /** Spec 001 D10: the daemon's temp directory, every child's `TMPDIR`, `TMP` and `TEMP`. */
  readonly tempDir?: AbsolutePath;
  /**
   * Spec 001 D12: the mark every child carries so the daemon finds what a
   * test leaves running, as its Vitest workers do (task 003-38).
   */
  readonly childEnv?: Readonly<Record<string, string>>;
  /**
   * The project's test files whose static closure is incomplete, with the
   * graph's reasons, told at open and after each batch (#193, spec 020
   * D14.4). Given, the adapter writes no note of them; absent, one note.
   */
  readonly closures?: (files: readonly (readonly [RelativePath, readonly string[]])[]) => void;
  /** Spec 015 D8 (row 015-86): coverage in the runs the adapter makes anyway; absent, none. */
  readonly coverage?: NodeTestCoverage;
  /**
   * Spec 020 D18 as amended (row 020-44): the gate's pool of process slots,
   * which every node:test entry's runs share (`NodeTestRunOptions.slots`).
   * Absent, as in the daemon: only `concurrency` bounds a run.
   */
  readonly slots?: NodeTestRunOptions["slots"];
  /**
   * Spec 020 row 020-43: told as each file of a run starts, and through what
   * it returns, as it ends (`NodeTestRunOptions.fileStarted`). Absent, as in
   * the daemon: none is told.
   */
  readonly fileStarted?: NodeTestRunOptions["fileStarted"];
}

/**
 * The node:test adapter of one configured project (spec 003 D1 to D6); see
 * `openProject`. Never rejects for the project's sake: D1, "a bad entry is a
 * problem note with that project skipped, never a crash", and the composite
 * rejects a call as a whole when one adapter rejects (review wave 2, S1).
 *
 * A project whose `cwd` is not a directory, or whose graph cannot be built,
 * lists no files, keys `runnerVersion` "unavailable", and notes why once.
 * Each batch that could change that (the directory appears, or a path under
 * it changed) builds it again; the first that succeeds recreates the project.
 *
 * A Node that cannot run is D1's runner failure for this project only: one
 * note, `runnerVersion` "unavailable", and every run of its files `crashed`,
 * so its checks go `unknown`. Each batch probes again; the first that finds
 * it recreates the project, which re-keys it.
 */
export async function createNodeTestAdapter(
  project: NodeTestProject,
  options: NodeTestAdapterOptions,
): Promise<RunnerAdapter> {
  const root = realpathSync(options.root);
  const cwd = projectCwd(root, project);
  const where = slashes(relative(root, cwd)) || ".";
  const label = `node-test project ${JSON.stringify(project.name)}`;
  const note = options.note ?? (() => {});
  const context: ProjectContext = {
    project,
    root,
    cwd,
    label,
    adapterVersion: NODE_TEST_ADAPTER_VERSION,
    options,
    note: (text, topic) => note(`${label}: ${text}`, topic),
  };

  let inner: RunnerAdapter | null = null;
  /** Why the project cannot be built; `missing` when its `cwd` is no directory. */
  let failure: { readonly text: string; readonly missing: boolean } | null = null;
  const attempt = async (): Promise<boolean> => {
    const previous = failure?.text;
    if (!isDirectory(cwd)) {
      failure = { text: `cwd ${where} is not a directory`, missing: true };
    } else {
      try {
        inner = await openProject(context);
        failure = null;
        return true;
      } catch (error) {
        const reason = error instanceof Error ? error.message : String(error);
        failure = { text: `its module graph cannot be built: ${reason}`, missing: false };
      }
    }
    if (failure.text !== previous) {
      context.note(`${failure.text}; the project is skipped until that changes`);
    }
    return false;
  };
  await attempt();

  /** A batch that may fix the project: its directory appeared, or a path under it changed. */
  const mayFix = (paths: readonly InvalidatedPath[]) =>
    failure?.missing === true
      ? isDirectory(cwd)
      : where === "." || paths.some((p) => p.path.startsWith(`${where}/`));

  const broken = () => failure?.text ?? "not started";
  return {
    name: "node-test",
    adapterVersion: NODE_TEST_ADAPTER_VERSION,
    traits: nodeTestTraits({ tierSize: options.concurrency }),
    async invalidate(paths) {
      if (inner !== null) return inner.invalidate(paths);
      // Review 0.1.767 B2: a named touch wrote nothing, so it fixes nothing.
      const changed = paths.filter((p) => p.named !== true);
      const named = changed.length < paths.length && changed.length === 0;
      if (named || !mayFix(changed) || !(await attempt())) return { recreatedProjects: [] };
      context.note(`${where} builds again; the project started`);
      return { recreatedProjects: [project.name] };
    },
    affected: async (changed) =>
      inner === null ? { direct: [], transitive: [] } : inner.affected(changed),
    async closure(testFile) {
      if (inner === null) throw new Error(`${label}: ${broken()}`);
      return inner.closure(testFile);
    },
    enumerate: async (testFile) => (inner === null ? [] : inner.enumerate(testFile)),
    testFiles: async () => (inner === null ? [] : inner.testFiles()),
    environment: async () =>
      inner === null
        ? [
            projectEnvironment(
              root,
              project,
              { ok: false, error: broken() },
              [],
              NODE_TEST_ADAPTER_VERSION,
            ),
          ]
        : inner.environment(),
    run: async (testFiles, runOptions) =>
      inner === null ? unavailable(`${label}: ${broken()}`) : inner.run(testFiles, runOptions),
    close: async () => inner?.close(),
  };
}

function isDirectory(path: AbsolutePath): boolean {
  try {
    return statSync(path).isDirectory();
  } catch {
    return false;
  }
}

function slashes(path: string): string {
  return path.split(sep).join("/");
}
