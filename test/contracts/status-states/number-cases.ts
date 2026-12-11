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

export const NUMBER_CASES: readonly Case[] = [
  { name: "numbers-fractional-quiet", build: fractionalQuiet },
  { name: "numbers-stop-wait", build: stopWait },
];
