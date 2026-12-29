import { describe, expect, it } from "vitest";
import { squealBin } from "../../helpers/squeal-bin.js";
import { binaryOf, judge } from "../binary-gaps.js";
import { CASES, type CliCase, type CliFixture, caseTestId } from "./cases.js";
import { differences, type Ran, runBinary, runTypeScript } from "./parity.js";

/*
 * Spec 032 D7: every case's stdout bytes and exit code from `$SQUEAL_BIN`
 * equal TypeScript's, in process or, for a case with `locale` or `ownProcess`, in a
 * process of its own. Skipped when `SQUEAL_BIN` is unset, so
 * the ordinary suite and Squeal's own daemon never run a stale binary;
 * the `Rust` job sets it. A case listed in `BINARY_GAPS` for the binary
 * may fail only its listed lines, and fails when it passes.
 *
 * Timing: a case with `hold` locks a store while each side runs, and fails
 * as fixture-inconclusive when the lock went before a side ended
 * (`status-holds.ts`).
 */

const BIN = squealBin();
const RUN_MS = 30_000;

/**
 * One side's run under the case's `hold`, taken anew for each side
 * (timing: `status-holds.ts`): the lock is released after the run, which
 * must have ended under it and left the locked section out.
 */
async function held(
  c: CliCase,
  cwd: string,
  side: string,
  run: () => Ran | Promise<Ran>,
): Promise<Ran> {
  const hold = c.hold?.(cwd);
  if (hold === undefined) return run();
  let ran: Ran;
  try {
    ran = await run();
  } finally {
    hold.release(side, Date.now());
  }
  hold.omitted(side, ran.stdout);
  return ran;
}

const NATIVE_UPDATE_HELP = `  squeal update [--yes] [--version <tag>] [--prerelease] [--check] [--rollback]
                [--source <url-or-dir>]
                                List and stop all Squeal daemons, then switch to a
                                verified native bundle, or restore TypeScript.
                                --check reports only; scripts must pass --yes.
`;

// 032-1134: the native runner runs whole files only. Pin both stanzas so
// no other change to the TypeScript or native help slips through.
const TYPESCRIPT_WAIT_HELP = `                                --check shows the focused outcome of the named test
                                files' checks whose name holds the text, and asks for
                                nothing
  squeal status --wait <ms> [--full] [--json]
                                Wait up to <ms> until nothing is pending at the current
                                revision or a check changed, then print status (--full:
                                in full) and last the line saying why it returned
  squeal status --wait <ms> <path>... [--check <text>]... [--full] [--json]
                                Wait up to <ms> for the test files the paths select,
                                then give their verdict as status <path>... does,
                                --json in selection.testFiles too; --check runs first,
                                alone, the checks of each test file named by its own
                                path whose name holds the text, and returns with their
                                outcome, not the file's verdict: exit 1 when one
                                failed, else 3 (--json: selection.focused)
`;
const NATIVE_WAIT_HELP = `                                --check filters current stored results of test files
                                named by path. It requests no run.
  squeal status --wait <ms> [--full] [--json]
                                Wait up to <ms> for the test files affected by your
                                edits, not the rest of the worktree. Return early if
                                one of their checks changes. Print status (--full:
                                in full), then the reason for returning (--json: wait).
  squeal status --wait <ms> <path>... [--check <text>]... [--full] [--json]
                                Wait up to <ms> for the test files the paths select,
                                then give their verdict as status <path>... does,
                                --json in selection.testFiles too. --check filters
                                results, not runs: if needed, Squeal runs the whole
                                file. For each test file named by path, show stored
                                checks whose names contain the text and any file-load
                                failures. Exit 1 for a reported failure, else 3
                                (--json: selection.focused).
`;

function expectNativeHelp(expected: Ran): Ran {
  const source = expected.stdout.toString("utf8");
  if (!source.includes(TYPESCRIPT_WAIT_HELP)) {
    throw new Error("expected TypeScript help to contain the status --wait stanza");
  }
  const text = source.replace(TYPESCRIPT_WAIT_HELP, NATIVE_WAIT_HELP);
  const start = text.indexOf("  squeal update ");
  const end = text.indexOf("  squeal codex-runtime ensure ");
  if (start < 0 || end <= start) {
    throw new Error("expected TypeScript help to contain the squeal update stanza");
  }
  return {
    ...expected,
    stdout: Buffer.from(`${text.slice(0, start)}${NATIVE_UPDATE_HELP}${text.slice(end)}`, "utf8"),
  };
}

describe.skipIf(BIN === undefined)("CLI parity with $SQUEAL_BIN (spec 032 D7)", () => {
  const bin = BIN as string;
  const binary = binaryOf();
  it.each(CASES.map((c) => [caseTestId(c), c] as const))(
    "%s",
    async (id, entry) => {
      const recipe = entry.recipe();
      const fixture: CliFixture = typeof recipe === "string" ? { cwd: recipe } : recipe;
      const { cwd } = fixture;
      const c = fixture.env ? { ...entry, env: { ...entry.env, ...fixture.env } } : entry;
      // Rust reads before TypeScript can migrate an older code.sqlite. For writing commands
      // the recipe supplies a separate reference checkout, even when stdout names the cwd.
      const actual = await held(c, cwd, "the binary", () => runBinary(bin, c, cwd, RUN_MS));
      if (actual.error === null) fixture.verify?.(cwd, actual);
      const reference = fixture.reference?.() ?? cwd;
      const expected = await held(c, reference, "TypeScript", () =>
        runTypeScript(c, reference, RUN_MS),
      );
      if (expected.error !== null) throw new Error(`TypeScript's run: ${expected.error}`);
      fixture.verify?.(reference, expected);
      const target = id === "cli/help" && binary === "rust" ? expectNativeHelp(expected) : expected;
      const failed =
        actual.error === null
          ? differences(target, actual, c.compareStderr)
          : [`run: ${actual.error}`];
      const judged = judge(id, binary, failed, actual.error !== null);
      expect(judged.accepted, judged.message).toBe(true);
    },
    RUN_MS * 2,
  );
});
