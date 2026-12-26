import { execFileSync } from "node:child_process";
import {
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterEach } from "vitest";
import { WorktreePaths } from "../../../src/core/fs/worktree-paths.js";
import { observedInputs } from "../../../src/runners/observe/inputs.js";
import { takeRecorded } from "../../../src/runners/observe/read.js";
import { observeEnv, observeRecorder } from "../../../src/runners/observe/runtime.js";

const recorder = observeRecorder(
  new URL("../../../src/runners/observe/runtime.ts", import.meta.url),
);
const roots: string[] = [];

afterEach(() => {
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

export interface ObserveOptions {
  /** Symlinks to create, link path to target spelling. */
  readonly links?: Readonly<Record<string, string>>;
  /**
   * Attribute as a Vitest worker does, by `__vitest_worker__.filepath` set in
   * `main`'s process, so the settings in the env name no test file.
   */
  readonly viaVitest?: boolean;
  /**
   * Run `main` without the recorder: only `stdout` is meaningful. Its settings
   * name an output nothing writes, so a Squeal observing this test leaves
   * `main` alone too, as it does a test's own Squeal.
   */
  readonly off?: boolean;
  /** The `NODE_OPTIONS` the recorder joins, a project's own (task 001-390). */
  readonly inherited?: string;
}

/** A worktree holding `files`, and a run of `main` under the recorder attributed to `test.ts`. */
export function observe(
  files: Record<string, string>,
  main = "main.mjs",
  options: ObserveOptions = {},
) {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "squeal-recorder-")));
  roots.push(root);
  for (const [path, content] of Object.entries(files)) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), content);
  }
  for (const [path, target] of Object.entries(options.links ?? {})) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    symlinkSync(target, join(root, path));
  }
  const out = join(root, ".observe");
  mkdirSync(out);
  if (recorder === null) throw new Error("recorder.cjs not found");
  const env = observeEnv(recorder, { out, root, skip: [] }, options.inherited);
  const settings = JSON.parse(env.SQUEAL_OBSERVE ?? "{}");
  const test = join(root, "test.ts");
  const stdout = execFileSync(process.execPath, [join(root, main)], {
    cwd: root,
    encoding: "utf8",
    env: {
      PATH: process.env.PATH ?? "",
      ...(options.off
        ? { SQUEAL_OBSERVE: JSON.stringify({ out: join(root, ".off") }) }
        : {
            NODE_OPTIONS: env.NODE_OPTIONS ?? "",
            SQUEAL_OBSERVE: JSON.stringify(
              options.viaVitest ? settings : { ...settings, file: test },
            ),
          }),
      ...(options.viaVitest ? { VITEST_FILE: test } : {}),
    },
  });
  // one line per test file per append; every run here works for one test file
  const appends = readdirSync(out)
    .map((name) => readFileSync(join(out, name), "utf8").split("\n").filter(Boolean).length)
    .reduce((sum, n) => sum + n, 0);
  const all = takeRecorded(out);
  const recorded = all.get(test);
  const rel = (...sets: (Set<string> | undefined)[]) =>
    [...new Set(sets.flatMap((set) => [...(set ?? [])]))]
      .map((p) => p.slice(root.length + 1))
      .sort();
  return {
    stdout,
    appends,
    paths: rel(recorded?.paths, recorded?.missed),
    listed: rel(recorded?.listed),
    recursive: rel(recorded?.recursive),
    written: rel(recorded?.written),
    direct: rel(recorded?.direct),
    /** What the runners report for `test.ts`: `observedInputs` of the recorded files. */
    inputs: observedInputs(all, [{ project: "", path: "test.ts" }], new WorktreePaths(root)),
  };
}

/** The first line of a `viaVitest` main: the attribution a Vitest worker's state gives. */
export const VITEST_STATE = "globalThis.__vitest_worker__ = { filepath: process.env.VITEST_FILE };";
