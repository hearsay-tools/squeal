import { describe, expect, it } from "vitest";
import { ciCommand } from "../../src/cli/ci.js";
import { type Checkout, checkout, scratch, step } from "./checkout.js";

/*
 * Spec 018 D42, review 0.1.789 S2 (row 018-94): without Squeal, the
 * action's `squeal ci select`, `ci proof` and `ci record` read their
 * arguments as the CLI does (ci/args.sh). The same arguments go to both: a
 * usage error exits 2 from both with the same message and usage line, and
 * writes no output; arguments the CLI takes pass through both. Each runs
 * with Node below the floor and with no node at all.
 */

/** The CLI's exit code and error output for `ci <args>`, outside a git worktree. */
async function cli(args: readonly string[]): Promise<{ code: number; stderr: string }> {
  let stderr = "";
  const code = await ciCommand(args, {
    stdout: () => {},
    stderr: (text) => {
      stderr += text;
    },
    cwd: scratch("cli-usage"),
    env: {},
  });
  // A refusal only the plan shows (a `--shard` count) follows the plan's note on where it ran.
  const note = /^squeal ci select: \S+ is not inside a git worktree; running everything\n/m;
  return { code, stderr: stderr.replace(note, "") };
}

/** The fallback's run of `ci <args>`: its code, its error output without the warning, its outputs. */
function fallback(at: Checkout, args: readonly string[], env: Record<string, string>) {
  const ran = step(at, `${at.action}/bin/squeal`, ["ci", ...args], {
    ...env,
    RUNNER_TEMP: scratch("runner-temp"),
  });
  const stderr = ran.stderr
    .split("\n")
    .filter((line) => !line.startsWith("::warning "))
    .join("\n");
  return { code: ran.code, stderr, output: ran.output, stdout: ran.stdout };
}

const REFUSED: readonly (readonly string[])[] = [
  // The review's cases.
  ["select", "--target-seconds", "0"],
  ["select", "--bogus"],
  ["select", "--format", "invalid"],
  ["select", "--shard", "2"],
  // Every other rule of parseSelect.
  ["select", "--target-seconds", "x"],
  ["select", "--target-seconds", "1."],
  ["select", "--target-seconds=0.0"],
  ["select", "--shards", "0"],
  ["select", "--shards", "1.5"],
  ["select", "--shards", "2", "--target-seconds", "9"],
  ["select", "--max-shards", "3"],
  ["select", "--target-seconds", "9", "--max-shards", "0"],
  ["select", "--shard", "2/"],
  ["select", "--shard", "/2"],
  ["select", "--shard", "1/2/3"],
  ["select", "--shard", "4/3"],
  ["select", "--shards", "2", "--shard", "1/3"],
  ["select", "--target-seconds", "9", "--shard", "1/3"],
  ["select", "--out"],
  ["select", "--out", "--github-output"],
  ["select", "--format="],
  ["select", "--runner", "a", "--runner", "b"],
  ["select", "--to", "a", "--bogus", "--to", "b"],
  ["select", "-z"],
  ["select", "--relative-to-cwd", "--format", "args"],
  ["select", "--format", "args", "--runner", "vitest"],
  ["select", "--base"],
  ["select", "--github-output", "--shards", "0"],
  ["proof"],
  ["proof", "--json"],
  ["proof", "--against"],
  ["proof", "--against", "a", "--bogus"],
  ["proof", "--against=", "--json"],
  ["proof", "--head", "a", "--head", "b", "--against", "c"],
  ["proof", "--github-output", "--exit-code"],
  // Review 0.1.789-r2 N2: `--ignore` globs Squeal refuses, as far as a shell can tell (row 018-97).
  ["proof", "--against", "a", "--ignore", "!"],
  ["proof", "--against", "a", "--ignore", "/src/**"],
  ["proof", "--against", "a", "--ignore", "["],
  ["proof", "--against", "a", "--ignore=!!x"],
  ["proof", "--against", "a", "--ignore", "!!"],
  ["proof", "--against", "a", "--ignore", "!/src/**"],
  ["proof", "--against", "a", "--ignore", "a[b"],
  ["proof", "--against", "a", "--ignore", "[]"],
  ["proof", "--against", "a", "--ignore", "./["],
  ["proof", "--against", "a", "--ignore", "!docs/["],
  ["proof", "--against", "a", "--ignore", "a[b]c["],
  ["proof", "--against", "a", "--ignore", "a}["],
  ["proof", "--ignore", "docs/**", "--ignore", "[", "--ignore", "!", "--against", "a"],
  ["proof", "--ignore", "[", "--head", "a", "--head", "b", "--against", "c"],
  ["proof", "--ignore", "!"],
  ["record", "--out"],
  ["record", "--out", "d"],
  ["record", "--bogus", "--", "true"],
  ["record", "--"],
  ["record", "--shard", "3/2", "--", "true"],
  ["record", "--project", "p", "--", "true"],
  ["record", "--select", "m", "--shard", "3/2", "--", "true"],
  ["record", "--select", "m", "--shard", "2", "--", "true"],
  ["record", "--select", "m", "--shard", "0/2", "--", "true"],
  ["record", "--select", "m", "--select", "n", "--", "true"],
  ["record", "--out", "a", "--out=b", "--", "true"],
  ["record", "--select", "--shard", "--", "true"],
];

/** Arguments the CLI takes: with no plan to refuse them against, both run everything. */
const ACCEPTED: readonly (readonly string[])[] = [
  ["select", "--shards", "01"],
  ["select", "--target-seconds", "1.5", "--max-shards", "2"],
  ["select", "--target-seconds=0.5"],
  ["select", "--shard", "02/3"],
  ["select", "--format", "list", "-z"],
  ["select", "--base", "x", "--to=y", "--export", "a", "--export", "b", "--project", "p"],
  ["select", "--runner", "node-test", "--target-node", "22", "--target-platform", "linux"],
  ["select", "--target-arch", "x64", "--match-runner-env", "--github-output"],
  ["proof", "--against", "a", "--against=b", "--head", "h", "--ignore", "docs/**"],
  ["proof", "--against", "a", "--export", "e", "--json", "--no-config-ignore"],
  ["proof", "--against", "a", "--ignore", "docs/**", "--ignore", "!docs/**/probes/**"],
  ["proof", "--against", "a", "--ignore", "[]]", "--ignore", "[!a]", "--ignore", "[a-z]/**"],
  ["proof", "--against", "a", "--ignore", "[{]", "--ignore", "./docs/**"],
  // Row 018-98: a label for the parts, no manifest needed (Node by path: one case empties PATH).
  ["record", "--shard", "2/6", "--", process.execPath, "-e", ""],
];

/**
 * `--ignore` globs the CLI refuses for a reason the shell does not read
 * (braces): the fallback takes them and still proves nothing (row 018-97).
 */
const UNTOLD: readonly (readonly string[])[] = [
  ["proof", "--against", "a", "--ignore", "{a"],
  ["proof", "--against", "a", "--ignore", "a{["],
];

const UNABLE: readonly [string, () => Checkout, () => Record<string, string>][] = [
  ["Node below the floor", () => checkout({ floor: "999.0" }), () => ({})],
  ["no node on the PATH", () => checkout(), () => ({ PATH: scratch("empty") })],
];

describe("the fallback's usage errors are the CLI's", () => {
  for (const [why, make, envOf] of UNABLE) {
    it(`refuses what the CLI refuses, with its message and no output: ${why}`, async () => {
      const at = make();
      const env = envOf();
      for (const args of REFUSED) {
        const theirs = await cli(args);
        expect({ args, code: theirs.code }).toEqual({ args, code: 2 });
        expect({ args, ...fallback(at, args, env) }).toEqual({
          args,
          code: 2,
          stderr: theirs.stderr,
          output: "",
          stdout: "",
        });
      }
    });

    it(`takes what the CLI takes: ${why}`, async () => {
      const at = make();
      const env = envOf();
      for (const args of ACCEPTED) {
        const theirs = await cli(args);
        const ours = fallback(at, args, env);
        expect({ args, cli: theirs.code, fallback: ours.code }).toEqual({
          args,
          cli: 0,
          fallback: 0,
        });
      }
    });

    it(`proves nothing on a glob only Squeal can refuse: ${why}`, async () => {
      const at = make();
      const env = envOf();
      for (const args of UNTOLD) {
        const theirs = await cli(args);
        const ours = fallback(at, [...args, "--github-output"], env);
        expect({ args, cli: theirs.code, fallback: ours.code, output: ours.output }).toEqual({
          args,
          cli: 2,
          fallback: 0,
          output: "proven=false\nmatched_commit=\ndiff_count=0\n",
        });
      }
    });
  }
});
