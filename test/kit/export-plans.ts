import { readFileSync, realpathSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { installJest, JEST_MAJORS } from "../helpers/jest-env.js";
import { PYTHONS, syncFixture } from "../helpers/pytest-env.js";
import { judge } from "./judge.js";
import { plans } from "./plan.js";

/*
 * Journal bridge (032-304, consumed by 032-308). From the repository root:
 *
 *   pnpm exec tsx test/kit/export-plans.ts --export <plans.json>
 *   pnpm exec tsx test/kit/export-plans.ts --prepare <scratch>/bindings.json
 *   pnpm exec tsx test/kit/export-plans.ts --judge <facts.json>
 *
 * Export is deterministic and needs no installs beyond the repository's own.
 * Prepare once per Node in a fresh disposable directory outside the checkout.
 * It provisions both pinned installs and both external environments. The caller
 * removes that directory after all plays, including on failure. Bind only the
 * first component of paths starting with '$' using the returned object (file
 * keys, edit path/beside/remove, link targets and policy executable paths).
 * Do not substitute inside source text or resolve the interpreter symlink.
 *
 * For each plan, start a fresh store and clean environment with isolated home
 * and temp. Apply env and unset. On each open plant files as UTF-8, write
 * policy as squeal.config.json, and restore links even in the linked checkout.
 * Run all tests in plan order. Remove the stale cut marker before a cut run.
 * Edit by writing path, removing remove, then writing beside. External edits
 * recheck rather than invalidate. Clean up external files after each form.
 *
 * Return one JSON array in plan order: {id, errors: string[], steps: [...]}
 * per form. Include driver and cleanup errors in errors. Each step echoes
 * {at, tree, kind} (initial open is -1), plus exactly the fields in facts.ts:
 *
 *   open/restart: listed (test paths); switch: no more fields.
 *   lacks/holds: readers in 'of' order. path is the reader's test path;
 *     held/keyed are membership of the probed path in raw/keyed closure;
 *     listed includes every environment, including core additions.
 *   edit: sameStat (null unless requested, else did size and mtime match?),
 *     readers in 'reaches' order. held/keyed refer to the edit path. Report
 *     package imports, affected distance, actual recreation with changed
 *     environment, membership in this project's environment and stored direct
 *     mark. Do not infer direct from a reverse hit, or reach from a later run.
 *   run: raw end, cut (null unless requested, else wait outcome, signal cause
 *     or null, stop flag), files in 'tests' order. Include incomplete files,
 *     real check names/outcomes and observation paths from this run only.
 *
 * The judge derives its own expectations. Malformed input throws. Valid input
 * prints {accepted, forms} with each verdict and its lines, exit 0 only for
 * PASS or KNOWN throughout. A documented gap that passes fails this gate.
 */

/** Put all installs under the caller's disposable directory, not in the checkout. */
function prepare(file: string) {
  const tmp = process.env.TMPDIR;
  process.env.TMPDIR = realpathSync(dirname(file));
  try {
    const bindings: Record<string, string> = {
      $REPO: resolve(import.meta.dirname, "../.."),
      $NODE: process.execPath,
    };
    for (const major of JEST_MAJORS)
      bindings[`$JEST_${major}`] = realpathSync(join(installJest(major), "node_modules/jest"));
    for (const version of PYTHONS) {
      const synced = syncFixture(resolve(import.meta.dirname, "../keys/validity/python"), version);
      if (!synced.ok) throw new Error(synced.reason);
      bindings[`$VENV_${version}`] = dirname(dirname(synced.env.python));
    }
    return bindings;
  } finally {
    if (tmp === undefined) delete process.env.TMPDIR;
    else process.env.TMPDIR = tmp;
  }
}

export function main(args: string[], print: (output: string) => void = console.log): number {
  const [mode, file] = args;
  if (args.length === 2 && file) {
    if (mode === "--judge") {
      const result = judge(JSON.parse(readFileSync(file, "utf8")));
      print(JSON.stringify(result));
      return result.accepted ? 0 : 1;
    }
    if (mode === "--export" || mode === "--prepare") {
      writeFileSync(
        file,
        `${JSON.stringify(mode === "--export" ? plans() : prepare(file), null, 2)}\n`,
      );
      return 0;
    }
  }
  throw new Error(
    "usage: export-plans.ts --export plans.json | --prepare bindings.json | --judge facts.json",
  );
}

if (import.meta.main) process.exitCode = main(process.argv.slice(2));
