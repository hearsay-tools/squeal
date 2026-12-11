import { join } from "node:path";
import {
  CLOSURE_METHOD,
  checkKey,
  dependencyKeys,
  environmentHash,
  installedDependencies,
} from "../../../src/core/keys/index.js";
import type { AbsolutePath } from "../../../src/core/types/common.js";
import type { Case, KeyInput } from "../../keys/validity/case.js";
import { GOLDEN_KEYS } from "../../keys/validity/cases/key/golden.js";
import { INSTALLED_KEYS } from "../../keys/validity/cases/key/installed.js";
import { PNPM_KEYS } from "../../keys/validity/cases/key/pnpm.js";
import { writeTree } from "../../keys/validity/harness/shared.js";
import { runCase } from "../../keys/validity/harness.js";
import { hashTable, type Vector } from "./vector.js";

/*
 * Spec 032 D4: the validity corpus's `key` cases (`test/keys/validity/cases/key/`).
 * The keys are the validity harness's own (`runCase`); beside them each
 * vector holds the parts a port computes on the way, read through the same
 * functions the harness calls: the installed fingerprint over the written
 * tree, the environment's installed input and the test file's dependency
 * segment. The two readings must give the same keys, or generation throws.
 */

const KEY_CASES: readonly Case[] = [...GOLDEN_KEYS, ...INSTALLED_KEYS, ...PNPM_KEYS];

interface Parts {
  readonly installed: {
    readonly fingerprint: string;
    readonly note: string | null;
    readonly patches: string;
  } | null;
  readonly environmentInstalled: string;
  readonly dependencies: string;
  readonly keys: { readonly env: string; readonly check: string };
}

/** The harness's `key` with each part it passes through. */
async function parts(input: KeyInput, scratch: string): Promise<Parts> {
  let core = input.core;
  let dependencies = input.dependencies ?? "";
  let installed: Parts["installed"] = null;
  if (input.installed !== undefined) {
    const root = writeTree(join(scratch, "install"), input.installed) as AbsolutePath;
    const read = await installedDependencies(root, root);
    installed = { fingerprint: read.fingerprint, note: read.note, patches: read.patches };
    core = { ...core, installedDependencies: read.fingerprint };
    if (input.packages !== undefined) {
      const keys = dependencyKeys(read, input.packages.environment);
      core = { ...core, installedDependencies: keys.environment };
      dependencies = keys.of(input.packages.testFile);
    }
  }
  const hashOf = hashTable(input.hashes);
  const env = environmentHash(core, input.runner, hashOf);
  const closure = {
    testFile: input.testFile,
    paths: input.closure,
    complete: true,
    method: CLOSURE_METHOD,
  };
  return {
    installed,
    environmentInstalled: core.installedDependencies,
    dependencies,
    keys: { env, check: checkKey(env, closure, hashOf, dependencies) },
  };
}

/** One vector per corpus `key` case; `scratch` is an empty directory they may write in. */
export async function corpusVectors(scratch: string): Promise<Vector[]> {
  const vectors: Vector[] = [];
  for (const [i, c] of KEY_CASES.entries()) {
    if (c.kind !== "key") throw new Error(`corpus key case "${c.name}" is a ${c.kind} case`);
    const harness = await runCase(c, join(scratch, `harness-${i}`), join(scratch, "no-runtime"));
    const output = await parts(c.input, join(scratch, `parts-${i}`));
    if (JSON.stringify(harness.keys) !== JSON.stringify(output.keys)) {
      throw new Error(
        `corpus key case "${c.name}": the harness keyed ${JSON.stringify(harness.keys)}, the parts ${JSON.stringify(output.keys)}`,
      );
    }
    vectors.push({ kind: "corpusKey", name: c.name, input: c.input, output });
  }
  return vectors;
}
