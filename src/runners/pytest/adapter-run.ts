import { join } from "node:path";
import { toAbsolute } from "../../core/fs/paths.js";
import type { AbsolutePath } from "../../core/types/common.js";
import type { TestFileRef } from "../../core/types/keys.js";
import type { PytestProject } from "../../core/types/policy.js";
import {
  type CheckRunResult,
  isSlowLane,
  type RunOptions,
  type RunReport,
} from "../../core/types/runner.js";
import { isGroupLane } from "../../core/types/scheduler.js";
import { focusedTexts, holdsCheckText } from "../focus.js";
import type { PytestAdapterOptions } from "./adapter.js";
import { type CollectionNames, enumerate } from "./enumerate.js";
import { environmentFingerprint, readEnvironmentFiles } from "./environment/fingerprint.js";
import type { PytestEnvironment } from "./environment/index.js";
import { outsideEditables, syncNote } from "./environment/states.js";
import { type PytestRun, runPytest } from "./run/run.js";

export type ReadyEnvironment = Extract<PytestEnvironment, { state: "ready" }>;

export interface ProjectRun {
  readonly root: AbsolutePath;
  readonly project: PytestProject;
  readonly environment: ReadyEnvironment;
  readonly names: CollectionNames;
  readonly options: PytestAdapterOptions;
}

/** A tier's run, or why it stored nothing because the environment moved. */
export type RunOutcome =
  | { readonly kind: "ran"; readonly run: PytestRun; readonly report: RunReport }
  | { readonly kind: "moved"; readonly report: RunReport };

/**
 * D2's fingerprint of the environment as it is now. Spec 027 D3 (review
 * 0.1.642, B1): an admitted outside editable's directory and finder are not
 * among the fingerprint's files, so the admission condition is read again
 * here; once an outside editable resolves code, the fingerprint moves, and
 * admission, a quiet recheck and a run's before and after checks all see it.
 */
export function currentFingerprint(root: AbsolutePath, environment: ReadyEnvironment): string {
  const { env, python } = environment.discovery;
  const refused = outsideEditables(root, env).length > 0 ? ":editable-outside" : "";
  return `${environmentFingerprint(readEnvironmentFiles(env, python))}${refused}`;
}

/**
 * Spec 007 D6 through `runPytest`, with D2's sync check around it: an
 * environment whose fingerprint moved since it was keyed, or during the
 * run, stores nothing (`moved`), and the adapter reads it again at the next
 * call. A completed file whose module skipped itself is listed in
 * `skippedFiles`, for the core to skip the checks it knows of the file (D6:
 * "a module-level skip skips the file's known checks"), with a `skip` for
 * each check the file lists statically as the fallback for a file the core
 * never saw (task 007-23).
 */
export async function runProject(
  context: ProjectRun,
  testFiles: readonly TestFileRef[],
  runOptions: RunOptions,
): Promise<RunOutcome> {
  const { root, project, environment, options } = context;
  const note = syncNote(project, environment.fingerprint, currentFingerprint(root, environment));
  if (note !== null) return { kind: "moved", report: unavailable(note) };
  const inGroup = groupRun(runOptions.lane);
  const run = await runPytest({
    root,
    project,
    environment,
    files: testFiles,
    logDir: join(runOptions.logDir, "pytest", encodeURIComponent(project.name)),
    timeoutMs: runOptions.timeoutMs,
    // A group's tier starts every file it holds, each alone (004 D2, 007 D6, 019 D3).
    ...concurrencyOf(inGroup, options.concurrency?.(), runOptions.workers),
    ...(options.batchSize === undefined ? {} : { batchSize: options.batchSize() }),
    ...(inGroup ? { alone: () => true } : {}),
    ...(options.cacheDir === undefined ? {} : { cacheDir: options.cacheDir }),
    ...(options.runtimeDir === undefined ? {} : { runtimeDir: options.runtimeDir }),
    childEnv: childEnvOf(options, runOptions.childEnv),
    ...(runOptions.stop === undefined ? {} : { signal: runOptions.stop }),
    ...(runOptions.checks === undefined ? {} : { checks: runOptions.checks }),
    idleIo: lowRun(runOptions),
  });
  const after = syncNote(project, environment.fingerprint, currentFingerprint(root, environment));
  if (after !== null) return { kind: "moved", report: unavailable(after) };
  const skipped = await Promise.all(
    run.skippedFiles.map(({ testFile }) =>
      skipKnown(root, testFile, context.names, focusedTexts(runOptions.checks, testFile)),
    ),
  );
  const report: RunReport =
    skipped.length === 0
      ? run.report
      : {
          ...run.report,
          results: [...run.report.results, ...skipped.flat()],
          skippedFiles: run.skippedFiles,
        };
  return { kind: "ran", run, report };
}

/**
 * The processes a run starts at once (row 026-33, #292): the project's
 * concurrency, no more than the tier's grant, `workers`, at least 1; none
 * stated in a group's run, which starts every file alone, or with neither.
 */
function concurrencyOf(
  inGroup: boolean,
  size: number | undefined,
  workers: number | undefined,
): { concurrency?: number } {
  if (inGroup) return {};
  if (workers === undefined) return size === undefined ? {} : { concurrency: size };
  const granted = Math.max(1, Math.floor(workers));
  return { concurrency: size === undefined ? granted : Math.min(size, granted) };
}

/**
 * A run in a check group's lane, `slow:pytest` or `group:<name>:pytest`
 * (004 D2; spec 019 D3, rows 019-10 and 019-12, `isGroupLane`).
 */
function groupRun(lane: string | undefined): boolean {
  return lane !== undefined && isGroupLane(lane);
}

/** Whether a run carries `"low"` priority (019 D3, row 025-46). */
function lowRun(options: Pick<RunOptions, "priority" | "lane">): boolean {
  return (options.priority ?? (isSlowLane(options.lane ?? "") ? "low" : "normal")) === "low";
}

/**
 * A `skip` for every check a skipped module lists statically: the fallback
 * of `skippedFiles`. In a focused run, for those that hold a text only.
 */
async function skipKnown(
  root: AbsolutePath,
  testFile: TestFileRef,
  names: CollectionNames,
  texts: readonly string[] | null,
): Promise<CheckRunResult[]> {
  const listed = await enumerate(toAbsolute(root, testFile.path), testFile, names).catch(() => []);
  const selected =
    texts === null ? listed : listed.filter(({ check }) => holdsCheckText(check.fullName, texts));
  return selected.map(({ check, location }) => ({
    check,
    outcome: "skip",
    durationMs: 0,
    location,
    errors: [],
  }));
}

/** The adapter's child mark and temp directory, the run's lane mark over them (004-18). */
function childEnvOf(
  options: PytestAdapterOptions,
  runEnv: Readonly<Record<string, string>> | undefined,
): Readonly<Record<string, string>> {
  const { tempDir } = options;
  return {
    ...options.childEnv,
    ...runEnv,
    ...(tempDir === undefined ? {} : { TMPDIR: tempDir, TMP: tempDir, TEMP: tempDir }),
  };
}

/** A run of a project that cannot run: nothing completed (001 D12). */
export function unavailable(failure: string): RunReport {
  return {
    end: "crashed",
    durationMs: 0,
    completedFiles: [],
    results: [],
    fileErrors: [],
    failure,
  };
}
