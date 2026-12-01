import { describe, expect, it } from "vitest";
import { expireConsumers } from "../../src/core/delivery/expiry.js";
import { registeredRow, registration } from "../../src/core/delivery/registered.js";
import { writeRow } from "../../src/core/delivery/session-rows/io.js";
import { CLEAR } from "../../src/core/delivery/session-rows/row.js";
import { worktreeMetaKey } from "../../src/core/types/store.js";
import { CONSUMER_EXPIRY_MS } from "../../src/core/types/store-records.js";
import { committedRepo, pendingLint, status } from "./stop-no-edit-helpers.js";
import { decision, HARNESSES, type Harness, mainConsumer } from "./stop-slow-helpers.js";

/*
 * Row 005-138 step 4 probe: shows that `stopTurn` (`src/harness/shared/stop.ts:162`)
 * calls `readTree` (`src/harness/shared/no-edit.ts:67`), which reads `registered`,
 * BEFORE `newsText` (`stop.ts:166, 317`) registers an expired main-agent consumer.
 *
 * Today, the 12-hour expiry leaves the `registered` row intact, so `readTree`
 * sees the expired row's `head`, runs `git status`, caches a clean tree, and
 * `unchangedSinceRegistration` after re-registration allows Stop to pass without
 * blocking. Clearing `registered` at the 12-hour expiry makes `readTree` see
 * `null`, skip `git status`, and causes Stop to block on the untouched check
 * (a second visible change beyond row 005-138's approved scope).
 */

async function expiredBeforeScan(harness: Harness) {
  const r = committedRepo();
  // Register before a daemon start scan (or after a daemon restart), so
  // `seesEveryChange` is false and the no-edit proof depends on `readTree`.
  r.store.meta.delete(worktreeMetaKey("daemonBootstrapped", r.worktreeId));
  await harness.startTurn(r);
  const consumer = mainConsumer(r);
  pendingLint(r);
  expect(status(r)).toBe("");

  const expiredAt = Date.now() + CONSUMER_EXPIRY_MS + 1;
  const expired = expireConsumers(r.store, expiredAt);
  expect(expired).toEqual([consumer]);
  expect(r.store.consumers.get(consumer)).toBeNull();
  return { r, consumer };
}

describe.each(HARNESSES)(
  "Stop after 12-hour expiry reads `registered` before re-registering, $name (005-138 step 4)",
  (harness) => {
    it("today: `registered` survives 12h expiry, so `readTree` runs before `newsText` and Stop does not block", async () => {
      const { r, consumer } = await expiredBeforeScan(harness);
      // Today, 12-hour expiry leaves `registered` behind.
      expect(registration(r.store, consumer)).not.toBeNull();

      const out = decision(await harness.stop(r));
      expect(out).toEqual({});
    });

    it("if 12h expiry clears `registered`: `readTree` sees null before `newsText` registers, and Stop blocks", async () => {
      const { r, consumer } = await expiredBeforeScan(harness);
      // Simulate what row 005-138's 12-hour expiry clear of `registered` would do.
      r.store.transaction(() => writeRow(r.store, consumer, registeredRow, CLEAR));
      expect(registration(r.store, consumer)).toBeNull();

      const out = decision(await harness.stop(r));
      expect(out.decision).toBe("block");
      expect(out.reason).toContain("untouched.js");
    });
  },
);
