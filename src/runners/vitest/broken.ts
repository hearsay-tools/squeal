import { sep } from "node:path";
import type { SerializedError, Vitest } from "vitest/node";
import type { WorktreePaths } from "../../core/fs/worktree-paths.js";
import type { AbsolutePath } from "../../core/types/common.js";
import { closeEmptied } from "./empty-closed.js";
import { errorText, type RunCollector } from "./reporter.js";
import { type RunExecution, settleWithin } from "./run.js";

/**
 * Where an instance keeps its own files: the directories the forks pool
 * copies transformed modules into (`TestProject.tmpDir`, and Vitest's
 * internal `_tmpDir` for the root). Read when the instance starts, because
 * `close()` clears `_tmpDir`.
 */
export function instanceTempDirs(vitest: Vitest): AbsolutePath[] {
  const root = (vitest as unknown as { _tmpDir?: unknown })._tmpDir;
  const dirs = vitest.projects.map((p) => p.tmpDir);
  if (typeof root === "string") dirs.push(root);
  return [...new Set(dirs.filter((dir) => typeof dir === "string"))];
}

/** What a file-level error is judged against. */
export interface InstanceFiles {
  readonly paths: WorktreePaths;
  readonly tempDirs: readonly AbsolutePath[];
}

/**
 * The first line of the first error of the run that the runner's own module
 * loading raised, or `null`; the run log has the whole error. Spec 001 D5: such an error says the instance is broken, not
 * that a test failed, so the run is a runner failure (lessons, defect 12).
 */
export function runnerFailure(collector: RunCollector, files: InstanceFiles): string | null {
  const errors = [
    ...[...collector.modules.values()].flatMap((m) => m.errors),
    ...collector.unhandledErrors,
  ];
  const error = errors.find((e) => isRunnerFailure(e, files));
  return error === undefined ? null : (errorText(error).split("\n")[0] ?? "");
}

/**
 * Closes an instance `runnerFailure` found broken and returns the run's
 * execution as a crash. Spec 001 D5: a runner failure, never a `fail`
 * stored under a key (lessons, defect 12). The caller starts a new instance
 * on its next call. A close that resolves empties the instance (task 013-06).
 */
export function closeBroken(
  vitest: Vitest,
  collector: RunCollector,
  broken: string,
): Promise<RunExecution> {
  return closeCrashed(
    vitest,
    collector,
    `the Vitest instance failed to load modules and is recreated: ${broken}`,
  );
}

/**
 * Closes an instance the run showed unfit and returns the run's execution as
 * a crash with `failure`; the caller starts a new instance on its next call.
 */
export async function closeCrashed(
  vitest: Vitest,
  collector: RunCollector,
  failure: string,
): Promise<RunExecution> {
  await closeEmptied(vitest).catch((error: unknown) =>
    collector.note(`close() of a broken instance failed: ${String(error)}`),
  );
  return { end: "crashed", failure, hung: false };
}

/** How long a crashed instance's close is awaited before the run returns (row 011-289). */
export const CRASH_CLOSE_MS = 5_000;

const CRASHED = "the run crashed on an error outside any test file";
/** The run log's note of a crashed instance closed (row 011-289). */
const RETIRED = `${CRASHED}: the instance is closed; the next run starts a new one`;
/** The run log's note of a crashed instance whose close did not settle in time (row 011-289). */
const UNSETTLED = `${CRASHED}: the instance's close did not settle within ${CRASH_CLOSE_MS} ms and is left to finish; the next run starts a new one`;

/**
 * Row 011-289 (`research/ci-crash-rekey-stall.md`): closes an instance whose
 * run an error outside any test file crashed (`unattributedErrors`). A worker
 * that died while Vitest's cancel waited for it leaves that cancel pending in
 * Vitest 5.0.3, and the instance's next run waits for it before it starts a
 * worker. The caller starts a new instance on its next call; the run's
 * report stays its own. The close is awaited for at most `CRASH_CLOSE_MS`:
 * one that has not settled by then is left to finish, and the run log says so.
 * Each statement is one emitted line, so the validity case of a crash runs
 * every line (`test/keys/key-format.test.ts`).
 */
export async function retireCrashed(vitest: Vitest, collector: RunCollector): Promise<void> {
  const failed = (error: unknown) =>
    collector.note(`close() of the crashed instance failed: ${String(error)}`);
  const closed = await settleWithin(
    closeEmptied(vitest).then(() => true, failed),
    CRASH_CLOSE_MS,
  );
  collector.note(closed === null ? UNSETTLED : RETIRED);
}

/**
 * True for (1) an ENOENT naming a path under the instance's temp
 * directories: a transform copy deleted under a live instance; (2) an error
 * raised by Vite's module runner whose message and stack name no project
 * file: the loader could not read a file of the installation, as during
 * `npm ci`. A test file's own import error names the importing file, a
 * syntax error is raised by the transform, and a module that throws while
 * imported is the top frame: all three stay a `fail`.
 */
export function isRunnerFailure(error: SerializedError, files: InstanceFiles): boolean {
  const text = `${error.message ?? ""}\n${error.stack ?? ""}`;
  if (isMissingFile(error) && mentionedPaths(text).some((p) => underAny(p, files.tempDirs))) {
    return true;
  }
  const top = topFrame(error.stack ?? "");
  if (top === null || !isModuleRunner(top)) return false;
  return !mentionedPaths(text).some(
    (p) => files.paths.isProjectFile(p) && !underAny(p, files.tempDirs),
  );
}

function isMissingFile(error: SerializedError): boolean {
  return error.code === "ENOENT" || /^ENOENT\b/.test(error.message ?? "");
}

/** Vite's module runner, which fetches and evaluates every module a test file imports. */
function isModuleRunner(file: AbsolutePath): boolean {
  return file.split(sep).join("/").endsWith("/vite/dist/node/module-runner.js");
}

/** Absolute paths in `text`, `file://` URLs included, without a `:line:column` suffix. */
function mentionedPaths(text: string): AbsolutePath[] {
  const found = text.matchAll(/(?:file:\/\/)?(\/[^\s'"`()[\]]+)/g);
  return [...found].map((m) => (m[1] ?? "").replace(/(?::\d+)+$/, ""));
}

/** The file of the first `at` frame of a stack, or `null`. */
function topFrame(stack: string): AbsolutePath | null {
  const line = stack.split("\n").find((l) => /^\s*at\s/.test(l));
  return line === undefined ? null : (mentionedPaths(line)[0] ?? null);
}

function underAny(path: AbsolutePath, dirs: readonly AbsolutePath[]): boolean {
  return dirs.some((dir) => path === dir || path.startsWith(`${dir}${sep}`));
}
