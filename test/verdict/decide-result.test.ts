import { describe, expect, it } from "vitest";
import type { FileVerdict, ReadEnd } from "../../src/core/types/verdict.js";
import { resultCode, resultOf, verdictOf } from "../../src/core/verdict/decide.js";
import { endOf, reading } from "./decide-fixture.js";

/*
 * Row 011-476 (split under 011-477, review 0.1.711 N1): pure table for the
 * result-word precedence order in `src/core/verdict/decide.ts`.
 */

describe("resultOf selectionResult table (row 011-476)", () => {
  const PASSING = verdictOf(reading()).counts;
  const PND = { byClass: { current: 1, pending: 1, stale: 0, unknown: 0 } };
  const FAIL = { failures: { tests: 1, testFiles: 0 } };
  const STALE = { byClass: { current: 1, pending: 0, stale: 1, unknown: 0 } };
  const UNK_F = { byClass: { current: 1, pending: 0, stale: 0, unknown: 1 }, ...FAIL };
  const UNLISTED = { ...PND, unlisted: true };
  type Row = [string, string, Partial<ReadEnd>, Partial<FileVerdict> | undefined];
  const r = (
    name: string,
    word: string,
    end: Partial<ReadEnd> = {},
    counts?: Partial<FileVerdict>,
  ): Row => [name, word, end, counts];

  const rows: Row[] = [
    r("every file current and passing", "pass"),
    r("a current failure", "fail", {}, FAIL),
    r("failure beside unmatched path", "fail", { unmatched: 1 }, FAIL),
    r("failure beside not-run test file", "fail", { notRun: 1 }, FAIL),
    r("focused answer with no failed check", "none: focused", { outcome: "focused" }),
    r("focused answer with a failed check", "fail", { outcome: "focused", focusFailed: true }),
    r("no daemon", "none: no-daemon", { outcome: "no-daemon" }, PND),
    r(
      "lapsed heartbeat beside pending file",
      "none: lapsed",
      { outcome: "timeout", lapsed: true },
      PND,
    ),
    r("lapsed heartbeat beside unstored pass", "none: lapsed", {
      outcome: "timeout",
      lapsed: true,
      passReached: false,
    }),
    r("lapsed heartbeat, every file current", "none: lapsed", { lapsed: true }),
    r("lapsed covered, every file current", "pass", { lapsed: true, lapseCovered: true }),
    r("lapsed covered, current failure", "fail", { lapsed: true, lapseCovered: true }, FAIL),
    r("lapsed covered beside unmatched path", "none: unmatched", {
      lapsed: true,
      lapseCovered: true,
      unmatched: 1,
    }),
    r("no daemon before covered lapse", "none: no-daemon", {
      outcome: "no-daemon",
      lapsed: true,
      lapseCovered: true,
    }),
    r("queued file on hold", "none: on-hold", { outcome: "on-hold" }, PND),
    r("only slow files left for a pause", "none: paused", { outcome: "slow" }),
    r("pass not stored, every file current", "none: unsynced", {
      outcome: "timeout",
      passReached: false,
    }),
    r("pass past the results' revision", "none: unsynced", {
      outcome: "timeout",
      passReached: false,
    }),
    r("snapshot whose sync daemon did not answer", "none: unsynced", {
      outcome: "timeout",
      passReached: false,
    }),
    r(
      "revision not listed beside pending file",
      "none: unlisted",
      { outcome: "timeout" },
      UNLISTED,
    ),
    r(
      "wait unanswered sync, file pending",
      "none: pending",
      { outcome: "timeout", passReached: true },
      PND,
    ),
    r("every file current at deadline, focused run out", "none: pending", { outcome: "timeout" }),
    r("a stale file", "none: not-current", {}, STALE),
    r("a stale/unknown file beside a failure", "none: not-current", {}, UNK_F),
    r("not-run test file beside passing readers", "none: not-run", { notRun: 1, unmatched: 1 }),
    r("unmatched path beside passing files", "none: unmatched", { unmatched: 1 }),
    r("no path selects a file", "none: unmatched", { outcome: "unmatched", unmatched: 1 }),
    r("no path selects a file, one not-run", "none: not-run", {
      outcome: "unmatched",
      unmatched: 1,
      notRun: 1,
    }),
    r("no path selects a file, pending discovery", "none: unlisted", {
      outcome: "unmatched",
      unmatched: 1,
      pendingDiscovery: 1,
    }),
  ];

  it.each(rows)("%s -> %s", (_, expected, endOverride, countsOverride) => {
    const counts = countsOverride === undefined ? PASSING : { ...PASSING, ...countsOverride };
    const got = resultOf(counts, endOf(endOverride));
    const word = got.result === "none" ? `none: ${got.reason}` : got.result;
    expect(word).toBe(expected);
    expect(resultCode(got)).toBe(got.result === "pass" ? 0 : got.result === "fail" ? 1 : 3);
  });
});
