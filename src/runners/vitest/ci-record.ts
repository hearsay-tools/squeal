import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join, sep } from "node:path";
import { fileURLToPath } from "node:url";
import type { Certify } from "../../core/ci/certify.js";
import { type Recorded, readRecorded, signedPaths } from "../../core/ci/inputs.js";
import { ownMap } from "../../core/ci/own-map.js";
import type {
  PartCoverage,
  PartEnd,
  PartFile,
  PartProject,
  PartRecords,
  PartShard,
} from "../../core/ci/parts.js";
import type { MapWorker } from "../../core/code/coverage/mapper.js";
import type { WorktreePaths } from "../../core/fs/worktree-paths.js";
import type { ObjectFormat } from "../../core/hash/blob.js";
import type { AbsolutePath, RelativePath } from "../../core/types/common.js";
import { takeRecorded } from "../observe/read.js";
import {
  OBSERVE_VARIABLE,
  observeEnv,
  observeRecorder,
  recorderOption,
  unobservedEnv,
} from "../observe/runtime.js";
import { withGiven } from "../process/ci-given.js";
import { ownNodeOptions } from "../process/recorders.js";
import { readRawRuns, recordedRun } from "./ci-runs.js";
import { SELECT_VARIABLE, type SelectSlice } from "./ci-select.js";

/*
 * Spec 018 D8 (row 018-16): `squeal ci record` around the project's own
 * Vitest command. No instance of Squeal's: the command's own Vitest runs,
 * with the recorder (`recorder.cjs`) in its workers and a hook
 * (`vitest-ci.cjs`) in every process, both through `NODE_OPTIONS`. The hook
 * writes each Vitest process's run into a private temp directory, and in
 * every process the evidence of what it read as it read it (`evidence.cjs`,
 * D9 as amended 2026-11-09); `finish` turns each run into a part's body. No
 * daemon, no store, no key.
 */

/** `finish`'s only note when the command ran no Vitest process. */
export const NO_VITEST_RUN = "no Vitest run in this command: nothing recorded";

/** The env variable carrying the hook's settings (`vitest-ci.cjs`). */
export const CI_RECORD_VARIABLE = "SQUEAL_CI_RECORD";

/**
 * Row 018-60 (review of 0.1.580 S1): the markers node:test's CI hook
 * (`node-test-ci.cjs`) sets in a node:test test's process, which make every
 * process below it that test's own. The same names as that hook's, in its
 * folder (`src/runners/node-test/`), which this one cannot import
 * (`test/runners/boundaries.test.ts`).
 */
const NESTED_FILE = "SQUEAL_CI_NODE_TEST_FILE";
const NESTED_PROCESS = "SQUEAL_CI_NODE_TEST_PROCESS";

/**
 * `env` with neither marker: the command starts with none. Only a process
 * inside a node:test test carries them, so one inherited from the CI job's
 * own environment would read every process of this command as nested, and
 * no part would be written.
 */
const withoutNestedRun = (env: NodeJS.ProcessEnv): NodeJS.ProcessEnv => {
  const next = { ...env };
  delete next[NESTED_FILE];
  delete next[NESTED_PROCESS];
  return next;
};

/** One Vitest process's run, as a part holds it below its header. */
export interface RecordedRun {
  readonly end: PartEnd;
  readonly runnerVersion: string;
  readonly shard: PartShard;
  readonly observing: boolean;
  readonly projects: readonly PartProject[];
  readonly testFiles: readonly PartFile[];
  /** Spec 020 D13: whether the provider was in the run; absent when the hook said nothing of it. */
  readonly coverage?: PartCoverage;
  /** The records `testFiles` name; absent when none was made. */
  readonly records?: PartRecords;
}

/**
 * Spec 020 D13: Squeal's coverage provider and the records' worker the hook
 * adds to the run, or why this Squeal has none.
 */
export type RecordingCoverage =
  | { readonly provider: AbsolutePath; readonly worker: MapWorker }
  | { readonly missing: string };

export interface RecordingOptions {
  readonly paths: WorktreePaths;
  /** The env the command would run with. */
  readonly env: NodeJS.ProcessEnv;
  /** Policy `observe.runtimeInputs`. */
  readonly observe: boolean;
  /** Policy `env.allowlist`. */
  readonly allowlist: readonly string[];
  readonly squealVersion: string;
  /** Where the private directory goes; default the OS temp directory. */
  readonly tempDir?: AbsolutePath;
  /** The repository's object format: the evidence hashes files as git does. */
  readonly objectFormat: ObjectFormat;
  readonly coverage: RecordingCoverage;
  /**
   * Spec 018 D39 (row 018-92): the `--select` filter the hook puts on the
   * run's specs, written to a private file `SQUEAL_CI_SELECT` names; absent
   * or `null`: every spec runs.
   */
  readonly select?: SelectSlice | null;
  /**
   * Row 018-47: another recording of the same command (node:test's,
   * `NodeTestAddition`): its hooks go after this one's in `NODE_OPTIONS`,
   * ahead of the project's own, and into the children's (`hooks`); its
   * settings join this one's, which then take the evidence for both.
   */
  readonly also?: {
    readonly hooks: readonly AbsolutePath[];
    readonly settings: Readonly<Record<string, unknown>>;
  };
}

export interface VitestRecording {
  /**
   * The env the command runs with: the recorder and the hook in
   * `NODE_OPTIONS`, and no node:test nested-run marker (row 018-60).
   */
  readonly env: NodeJS.ProcessEnv;
  /**
   * After the command exited: each Vitest process's run, a note for each
   * process that left none, the command's read-time evidence
   * (`readEvidence`), its file reads certified by `certify` (row 018-107),
   * the time its hooks took (row 018-29) and its touched paths (spec 018
   * D31).
   */
  finish(certify?: Certify): Recorded & {
    readonly runs: RecordedRun[];
    readonly notes: string[];
  };
  /** After the command exited: the paths its hooked reads took signatures of (`signedPaths`). */
  signed(): RelativePath[];
  /** Removes the private directory. */
  close(): void;
}

/** Whether `vitest` resolves from `root`, as the daemon loads it (`loadVitest`). */
export function vitestResolves(root: AbsolutePath): boolean {
  try {
    createRequire(join(root, "package.json")).resolve("vitest/package.json");
    return true;
  } catch {
    return false;
  }
}

/**
 * Where the hook sits relative to `module`, the running code's own file: from
 * a bundled CLI at `<plugin>/dist/cli/`, the plugin's `dist/ci/`
 * (`src/harness/build.ts` `CI_RUNTIME`); from the sources, `ci-runtime/`
 * beside this file. `null` when neither holds it.
 */
const HOOK_CANDIDATES = ["../ci/", "./ci/", "./ci-runtime/"] as const;

export function ciHook(module: URL = new URL(import.meta.url)): AbsolutePath | null {
  for (const candidate of HOOK_CANDIDATES) {
    const hook = fileURLToPath(new URL(`${candidate}vitest-ci.cjs`, module));
    if (existsSync(hook)) return hook;
  }
  return null;
}

/** The recording around one command; why not when this Squeal lacks its hook file. */
export function startRecording(options: RecordingOptions): VitestRecording | string {
  const hook = ciHook();
  if (hook === null) return "this Squeal has no vitest-ci.cjs (dist/ci/)";
  const recorder = options.observe ? observeRecorder() : null;
  const temp = mkdtempSync(join(options.tempDir ?? tmpdir(), "squeal-ci-"));
  const raw = join(temp, "raw");
  const observed = join(temp, "observe");
  const evidence = join(temp, "evidence");
  for (const dir of [raw, observed, evidence]) mkdirSync(dir);
  const { env: commandVariables, skip } = commandEnv(options, hook, recorder, temp, observed);
  const root = options.paths.root;
  const settings = JSON.stringify({
    ...options.also?.settings,
    // The hooks a child started with an env of its own gets back (`children.cjs`).
    hooks: [hook, ...(options.also?.hooks ?? [])],
    raw,
    variables: [...options.allowlist],
    evidence: { out: evidence, root, skip, format: options.objectFormat },
    coverage: coverageSettings(options, join(temp, "coverage")),
  });
  const select = options.select ?? null;
  // D39: a slice the job's own environment names never filters this run; only this one's does.
  const env = withoutNestedRun(
    ownMap([
      ...Object.entries({ ...options.env, ...commandVariables, [CI_RECORD_VARIABLE]: settings }),
      ...(select === null ? [] : [[SELECT_VARIABLE, selectFile(select, temp)] as const]),
    ]),
  );
  if (select === null) delete env[SELECT_VARIABLE];
  return {
    // Row 018-107: the command's processes see what they would unrecorded, once the hooks loaded.
    env: withGiven(options.env, env),
    signed: () => signedPaths(evidence),
    finish: (certify) => {
      const recorded = recorder === null ? null : takeRecorded(observed);
      const { runs, notes } = readRawRuns(raw);
      const context = { ...options, observing: recorder !== null, recorded };
      const none = runs.length === 0 && notes.length === 0;
      return {
        runs: runs.map((run) => recordedRun(run, context)),
        notes: none ? [NO_VITEST_RUN] : notes,
        ...readRecorded(evidence, certify),
      };
    },
    close: () => rmSync(temp, { recursive: true, force: true }),
  };
}

/**
 * D39: the slice's file in `temp`, which the evidence skips; the hook gets
 * its name, never the paths in the environment or argv, which have length
 * limits.
 */
function selectFile(slice: SelectSlice, temp: AbsolutePath): AbsolutePath {
  const file = join(temp, "select.json");
  writeFileSync(file, JSON.stringify(slice), { mode: 0o600 });
  return file;
}

/** `coverage.cjs`'s settings: the provider, the worker, where payloads go, the root records are relative to. */
function coverageSettings(options: RecordingOptions, dir: AbsolutePath) {
  const { coverage } = options;
  if ("missing" in coverage) return { off: "no-provider", note: coverage.missing };
  const { script, execArgv } = coverage.worker;
  const worker = execArgv === undefined ? { script } : { script, execArgv: [...execArgv] };
  const root = options.paths.root;
  return { provider: coverage.provider, worker, dir, root, format: options.objectFormat };
}

/**
 * `NODE_OPTIONS` with the recorder first, as the daemon's workers get it
 * (`observeEnv`), then the hook; without the recorder, another Squeal's is
 * left out (`unobservedEnv`). `skip`: what the recorder and the evidence
 * never record, the OS temp directory unless the worktree lies in it, as
 * `VitestObserver` skips it, and this run's own directory always.
 */
function commandEnv(
  options: RecordingOptions,
  hook: AbsolutePath,
  recorder: AbsolutePath | null,
  temp: AbsolutePath,
  observed: AbsolutePath,
): { env: Record<string, string>; skip: AbsolutePath[] } {
  const inherited = options.env.NODE_OPTIONS;
  const own = (inherited === undefined ? undefined : ownNodeOptions(inherited))?.trim() ?? "";
  const hookOption = recorderOption(hook, own);
  const withHook = own === "" ? hookOption : `${hookOption} ${own}`;
  const root = options.paths.root;
  const system = tmpdir();
  const skip = `${root}${sep}`.startsWith(`${system}${sep}`) ? [temp] : [system, temp];
  // Row 018-47: the other recording's hooks right after this one's, once `observeEnv` left out
  // every Squeal recorder of the inherited options (node:test's module recorder is one).
  const also = (options.also?.hooks ?? []).map((file) => recorderOption(file, own));
  const withAlso = (value: string) =>
    also.length === 0 ? value : value.replace(hookOption, `${hookOption} ${also.join(" ")}`);
  if (recorder === null) {
    return { env: { ...unobservedEnv(options.env), NODE_OPTIONS: withAlso(withHook) }, skip };
  }
  const env = observeEnv(recorder, { out: observed, root, skip }, withHook);
  return {
    env: {
      NODE_OPTIONS: withAlso(env.NODE_OPTIONS ?? withHook),
      [OBSERVE_VARIABLE]: env[OBSERVE_VARIABLE] ?? "",
    },
    skip,
  };
}
