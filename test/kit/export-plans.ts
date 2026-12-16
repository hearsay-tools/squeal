import { readFileSync, realpathSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { installJest, JEST_MAJORS } from "../helpers/jest-env.js";
import { PYTHONS, syncFixture } from "../helpers/pytest-env.js";
import { judge } from "./judge.js";
import { plans } from "./plan.js";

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
