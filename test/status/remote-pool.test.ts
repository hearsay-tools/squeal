import { describe, expect, it } from "vitest";
import { stackSummaryLine } from "../../src/core/runner-host/remote/summary.js";
import { formatStatus } from "../../src/core/status/format-status.js";
import {
  readRemotePool,
  remoteDormant,
  remoteOf,
  writeRemotePool,
  writeRemoteSummary,
} from "../../src/core/status/remote-status.js";
import { readStatus } from "../../src/core/status/snapshot.js";
import type { WorktreeId } from "../../src/core/types/common.js";
import { appendRevisions, fakeRepo, seedStore } from "./helpers.js";

/*
 * Spec 026 D23.1 (row 026-52): status names the pool a stacked entry's
 * daemon is bound to. `--json` carries `remotePool`, from its own row the
 * daemon writes at the bind, never parsed out of the summary line; it is
 * read only beside a summary. The stack's lines: dormant, bound here, and
 * bound to none, which still reads as dormant so a listing wait settles.
 */

const NOW = Date.UTC(2026, 10, 29, 12, 0, 0);

describe("the bound pool in status (D23.1)", () => {
  it("--json carries remotePool beside the summary; an empty pool removes it", () => {
    const repo = fakeRepo();
    const store = seedStore(repo);
    const wt = repo.mainId;
    store.worktrees.upsert({
      id: wt,
      root: repo.main,
      commonDir: repo.commonDir,
      isMain: true,
      registeredAt: 1,
      daemon: null,
    });
    appendRevisions(store, wt, 1, { head: null, dirty: true });
    const line = "pool local: runs are here (lease 1 of 2)";
    writeRemoteSummary(store, wt, line);
    writeRemotePool(store, wt, "local");
    const status = readStatus(repo.main);
    if (!status.available) throw new Error(status.message);
    expect(status.remote).toBe(line);
    expect(JSON.parse(JSON.stringify(status)).remotePool).toBe("local");
    expect(status.remoteState).toBeUndefined();
    expect(formatStatus(status, NOW).split("\n")).toContain(`Remote: ${line}`);

    writeRemotePool(store, wt, "");
    expect(readRemotePool(store, wt)).toBeUndefined();
    const none = readStatus(repo.main);
    if (!none.available) throw new Error(none.message);
    expect(none.remotePool).toBeUndefined();
  });

  it("reads the pool row only beside a summary", () => {
    const read: string[] = [];
    const meta = new Map<string, string>([["remote-pool:w1", "lan"]]);
    const store = {
      meta: {
        get: (key: string) => {
          read.push(key);
          return meta.get(key) ?? null;
        },
      },
    } as unknown as Parameters<typeof remoteOf>[0];
    expect(remoteOf(store, "w1" as WorktreeId)).toEqual({});
    expect(read).toEqual(["remote-summary:w1"]);
    meta.set("remote-summary:w1", "pool lan: ssh lan-box: awake");
    expect(remoteOf(store, "w1" as WorktreeId)).toEqual({
      remote: "pool lan: ssh lan-box: awake",
      remotePool: "lan",
    });
  });

  it("the stack's lines: dormant and bound to none read as dormant, bound here does not", () => {
    const pools = "local, lan-1";
    const passed = ["local full 2/2", "lan-1 unreachable (no route)"];
    const dormant = stackSummaryLine({ kind: "dormant" }, pools, []);
    expect(dormant).toBe("stack dormant: starts on first code edit or squeal run (local, lan-1)");
    const none = stackSummaryLine({ kind: "none", whenFull: "not-run" }, pools, passed);
    expect(none).toBe(
      'stack dormant: no pool free (local full 2/2; lan-1 unreachable (no route)); not run until the next code edit or squeal run (whenFull "not-run")',
    );
    expect(remoteDormant(dormant) && remoteDormant(none)).toBe(true);
    const here = stackSummaryLine({ kind: "here" }, pools, passed);
    const local = stackSummaryLine({ kind: "local", pool: "local", lease: null }, pools, []);
    expect(local).toBe("pool local: runs are here");
    expect(remoteDormant(here) || remoteDormant(local)).toBe(false);
    // D17.1: the idle release's line stands alone, so status prints it bare.
    const idle = "remote machine released after 5 min idle; the next run claims one";
    expect(stackSummaryLine({ kind: "remote", pool: "cloud", line: idle }, pools, [])).toBe(idle);
  });
});
