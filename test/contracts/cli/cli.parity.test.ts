import { describe, expect, it } from "vitest";
import { squealBin } from "../../helpers/squeal-bin.js";
import { binaryOf, judge } from "../binary-gaps.js";
import { CASES, caseTestId } from "./cases.js";
import { differences, type Ran, runBinary, runTypeScript } from "./parity.js";

/*
 * Spec 032 D7: every case's stdout bytes and exit code from `$SQUEAL_BIN`
 * equal TypeScript's, in process or, for a case with `locale`, in a
 * process of its own. Skipped when `SQUEAL_BIN` is unset, so
 * the ordinary suite and Squeal's own daemon never run a stale binary;
 * the `Rust` job sets it. A case listed in `BINARY_GAPS` for the binary
 * may fail only its listed lines, and fails when it passes.
 *
 * Timing: a case with `hold` locks a store while each side runs and reads
 * the busy timeout's outcome (`status-holds.ts`).
 */

const BIN = squealBin();
const RUN_MS = 30_000;

describe.skipIf(BIN === undefined)("CLI parity with $SQUEAL_BIN (spec 032 D7)", () => {
  const bin = BIN as string;
  const binary = binaryOf();
  it.each(CASES.map((c) => [caseTestId(c), c] as const))(
    "%s",
    async (id, c) => {
      const cwd = c.recipe();
      // The binary first: TypeScript's `code` may write the store it reads (it migrates an
      // older `code.sqlite`), and the binary reads none, so each reads the recipe's stores.
      // A case's `hold` is taken anew for each side (timing: `status-holds.ts`).
      let release = c.hold?.(cwd);
      const actual = runBinary(bin, c, cwd, RUN_MS);
      release?.();
      release = c.hold?.(cwd);
      let expected: Ran;
      try {
        expected = await runTypeScript(c, cwd, RUN_MS);
      } finally {
        release?.();
      }
      if (expected.error !== null) throw new Error(`TypeScript's run: ${expected.error}`);
      const failed =
        actual.error === null ? differences(expected, actual) : [`run: ${actual.error}`];
      const judged = judge(id, binary, failed, actual.error !== null);
      expect(judged.accepted, judged.message).toBe(true);
    },
    RUN_MS * 2,
  );
});
