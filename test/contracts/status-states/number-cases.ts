import type { Built, Case } from "./cases.js";
import { keys, LIVE_DAEMON, type Scratch, SLOW_POLICY, seed } from "./fixture.js";

/*
 * Review wave-2b B3: policy numbers as the JavaScript numbers the policy
 * validators accept (`src/core/daemon/policy.ts`). `quietMs`,
 * `slow.quietMs` and `stop.slowWaitMs` take any finite number of at least 0
 * (`atLeastZero`); `stop.maxHolds` and `runner.timeoutMs` any whole number
 * above 0 (`positiveInteger`, `Number.isInteger`), past `i64` too. The policy
 * file holds them as written; nothing here rounds.
 */

const LIVE = { state: "alive", lastHeartbeatAt: LIVE_DAEMON.heartbeatAt } as const;

/** A configured group and the continuous slow group with fractional quiet times. */
function fractionalQuiet(scratch: Scratch): Built {
  const { repo, store } = seed(scratch, {
    ...SLOW_POLICY,
    slow: { ...SLOW_POLICY.slow, quietMs: 1234.5 },
    checks: [
      { name: "fractional", runner: "vitest", tests: ["test/frac/**"], at: "edit", quietMs: 2.5 },
    ],
  });
  keys(store, repo.mainId, { "test/frac/a.test.ts": "queued" });
  return { repo, store, daemon: LIVE };
}

/**
 * Stop requires a configured group and the slow suite, with a fractional
 * `slowWaitMs`, `maxHolds` past `i64` and a run timeout past it as well,
 * which the unlisted revision's `callBoundMs` adds to.
 */
function stopWait(scratch: Scratch): Built {
  const { repo, store } = seed(scratch, {
    ...SLOW_POLICY,
    checks: [{ name: "gate", runner: "vitest", tests: ["test/gate/**"], at: "stop" }],
    stop: { requireSlowSuite: true, slowWaitMs: 4.5, maxHolds: 1e20 },
    runner: { timeoutMs: 1e20 },
  });
  // Revision 2 not listed yet: its `unlisted` standing names the runner part's bound.
  store.meta.set(`refined.${repo.mainId}`, "1");
  keys(store, repo.mainId, { "test/gate/a.test.ts": "queued" });
  return { repo, store, daemon: LIVE };
}

/**
 * Review wave-3 N1 (row 032-20): `readRefined` reads the refined revision
 * with `Number(raw)`. JavaScript's whitespace leaves out U+0085, so
 * `"\u00851"` is `NaN`: no refined revision, the runner part applied.
 * Rust's `char::is_whitespace` trims U+0085 and read revision 1. Review
 * wave-3b N1: an integral number past 64 bits stays the number JavaScript
 * reads (`1e20`; `0x10000000000000000` is 18446744073709552000), where a
 * cast to a 64-bit integer saturated it.
 */
function refinedNumber(raw: string): (scratch: Scratch) => Built {
  return (scratch) => {
    const built = stopWait(scratch);
    built.store.meta.set(`refined.${built.repo.mainId}`, raw);
    return built;
  };
}

export const NUMBER_CASES: readonly Case[] = [
  { name: "numbers-fractional-quiet", build: fractionalQuiet },
  { name: "numbers-stop-wait", build: stopWait },
  { name: "numbers-refined-next-line", build: refinedNumber("\u00851") },
  { name: "numbers-refined-past-64-bits", build: refinedNumber("1e20") },
  { name: "numbers-refined-hex-past-64-bits", build: refinedNumber("0x10000000000000000") },
];
