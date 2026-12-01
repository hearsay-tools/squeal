import { existsSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { createDelivery } from "../../src/core/delivery/delivery.js";
import { dropLeft, lastDeparture } from "../../src/core/delivery/expiry.js";
import { markLeaving } from "../../src/core/delivery/leaving.js";
import type { AbsolutePath } from "../../src/core/types/common.js";
import type { Consumer } from "../../src/core/types/delivery.js";
import type { Store } from "../../src/core/types/store.js";
import { LEAVING_GRACE_MS } from "../../src/core/types/store-records.js";
import { waiterLockPath } from "../../src/core/waiter-lock/waiter-lock.js";
import { freshStore, WT } from "../state/helpers.js";
import { fixedStatus, liveDaemon } from "./fakes.js";

/*
 * Row 005-133 (`docs/specifications/005-agent-adoption/research/told-facts.md`):
 * direct pins for end rules 76 (`dropLeft` re-reads the leaving mark inside
 * the removing transaction) and 77 (`drop` stamps the worktree's departure).
 */

const T0 = 1_000_000;
const C1: Consumer = { worktreeId: WT, sessionId: "s1", agentId: "main" };

const dirs: string[] = [];
afterEach(() => {
  for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});

describe("session end order rules (row 005-133)", () => {
  it("dropLeft keeps a consumer whose leaving mark was cleared between the outer read and the removing transaction (rule 76)", () => {
    const locksDir = mkdtempSync(join(tmpdir(), "squeal-005-133-end-")) as AbsolutePath;
    dirs.push(locksDir);
    const store = freshStore();
    store.consumers.register(C1, T0);
    store.transaction(() => markLeaving(store, C1, T0));
    const lock = waiterLockPath(locksDir, C1);
    writeFileSync(lock, "");

    const now = T0 + LEAVING_GRACE_MS + 1;
    let clearedBeforeTx = false;
    const racing: Store = Object.assign(Object.create(store) as Store, {
      transaction<T>(fn: () => T): T {
        if (!clearedBeforeTx) {
          clearedBeforeTx = true;
          store.transaction(() => markLeaving(store, C1, null));
        }
        return store.transaction(fn);
      },
    });

    expect(dropLeft(racing, WT, now, { locksDir })).toEqual([]);
    expect(clearedBeforeTx).toBe(true);
    expect(store.consumers.get(C1)).not.toBeNull();
    expect(existsSync(lock)).toBe(true);
  });

  it("unregister stamps the worktree's last departure time through drop (rule 77)", async () => {
    const store = freshStore();
    liveDaemon(store, WT);
    let now = T0;
    const delivery = createDelivery(store, { status: fixedStatus(), now: () => now });

    await delivery.register(C1, { atStart: true });
    expect(lastDeparture(store, WT)).toBeNull();

    now = T0 + 5_000;
    await delivery.unregister(C1);
    expect(lastDeparture(store, WT)).toBe(T0 + 5_000);
  });
});
