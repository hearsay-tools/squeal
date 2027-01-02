import { spawnSync } from "node:child_process";
import { mkdirSync } from "node:fs";
import { join, relative } from "node:path";
import { WorktreePaths } from "../../../../src/core/fs/worktree-paths.js";
import { listingPath, ObservedSets, observedMetaKey } from "../../../../src/core/keys/observed.js";
import { observedInputs } from "../../../../src/runners/observe/inputs.js";
import { takeRecorded } from "../../../../src/runners/observe/read.js";
import { OBSERVE_VARIABLE, observeEnv } from "../../../../src/runners/observe/runtime.js";
import type { CaseOutput, ObserveInput } from "../case.js";
import { scratchStore, writeTree } from "./shared.js";

/**
 * The observed set a run keeps (011 C3, C12): the tree's recorder in a child
 * Node that runs `input.script` in a fixture worktree, its observations read
 * and kept in a store's `meta` by the tree's code. The read paths and the
 * listings join the set as `observedGrowth` adds them for a file with an
 * empty closure in a worktree that ignores nothing. With `temporary`, each
 * directory the script printed stands as `<temporary N>`, so a random name
 * is the same at both trees. What a process the file started loaded
 * (`direct`, 016 D4, row 016-22) orders an edit's work and keys nothing, so
 * it is wording. So are `verifiedScratch`, `temporary`, `unshown`, `made`, `beside`, `unlisted`,
 * `gitKind`, `gitLook`, `absent` and `outside` (032-784, 032-787, 032-880, 032-886, 032-1021, 032-1308,
 * 032-1424): the engine reads
 * them only when it judges a run that just ended, and no stored row is read by them.
 */
export function observe(input: ObserveInput, scratch: string, runtime: string): CaseOutput {
  const root = writeTree(join(scratch, "worktree"), input.files);
  const out = join(scratch, "observed");
  mkdirSync(out, { recursive: true });
  const testFile = { project: "", path: input.testFile };
  const env = observeEnv(join(runtime, "recorder.cjs"), { out, root, skip: [] }, undefined);
  const settings = JSON.parse(env[OBSERVE_VARIABLE] ?? "{}") as Record<string, unknown>;
  const child = spawnSync(process.execPath, ["-e", input.script], {
    cwd: root,
    encoding: "utf8",
    env: {
      ...process.env,
      ...env,
      [OBSERVE_VARIABLE]: JSON.stringify({ ...settings, file: join(root, input.testFile) }),
    },
  });
  if (child.status !== 0) throw new Error(`the observed script failed: ${child.stderr}`);
  const observed = observedInputs(takeRecorded(out), [testFile], new WorktreePaths(root));
  const store = scratchStore(join(scratch, "store"));
  try {
    const sets = new ObservedSets(store);
    for (const o of observed) {
      const listed = [...o.directories, ...(o.recursive ?? [])].map(listingPath);
      sets.add(o.testFile, [...o.paths, ...listed]);
    }
    const keyed = observed.map(
      ({
        direct: _,
        verifiedScratch: _v,
        temporary: _t,
        unshown: _s,
        made: _m,
        beside: _b,
        gitKind: _g,
        gitLook: _l,
        unlisted: _u,
        absent: _a,
        outside: _o,
        ...rest
      }) => rest,
    );
    const outputs = { observed: keyed, kept: store.meta.get(observedMetaKey(testFile.project)) };
    const wording = {
      direct: observed.map((o) => o.direct ?? []),
      verifiedScratch: observed.map((o) => o.verifiedScratch ?? []),
      temporary: observed.map((o) => o.temporary ?? []),
      unshown: observed.map((o) => o.unshown ?? false),
      made: observed.map((o) => o.made ?? []),
      beside: observed.map((o) => o.beside ?? null),
      gitKind: observed.map((o) => o.gitKind ?? false),
      gitLook: observed.map((o) => o.gitLook ?? null),
      unlisted: observed.map((o) => o.unlisted ?? []),
      absent: observed.map((o) => o.absent ?? []),
      outside: observed.map((o) => (o.outside ?? []).map((path) => relative(root, path))),
    };
    return input.temporary === true
      ? { outputs: named(outputs, child.stdout), wording: named(wording, child.stdout) }
      : { outputs, wording };
  } finally {
    store.close();
  }
}

/** `outputs` with each directory `printed` names, one per line, as `<temporary N>`. */
function named(outputs: unknown, printed: string): unknown {
  const dirs = printed.split("\n").filter((line) => line !== "");
  const text = dirs.reduce(
    (out, dir, i) => out.replaceAll(dir, `<temporary ${i + 1}>`),
    JSON.stringify(outputs),
  );
  return JSON.parse(text);
}
