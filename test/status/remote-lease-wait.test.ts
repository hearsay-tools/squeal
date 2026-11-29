import { describe, expect, it } from "vitest";
import { listingSettled } from "../../src/cli/wait/listing.js";
import { stackSummaryLine } from "../../src/core/runner-host/remote/summary.js";
import { formatStatus } from "../../src/core/status/format-status.js";
import {
  DORMANT_UNLISTED,
  dormantUnlisted,
  leaseWaitOf,
  remoteDormant,
  unlistedText,
  writeRemoteSummary,
} from "../../src/core/status/remote-status.js";
import { readStatus } from "../../src/core/status/snapshot.js";
import type { StatusHeader } from "../../src/core/types/status.js";
import { appendRevisions, fakeRepo, seedStore } from "./helpers.js";

/*
 * Spec 026 D21.3, D21.4 (row 026-54): a stack waiting for a lease reads
 * dormant, with each pool's state, so a listing wait settles at once; its
 * unlisted line says a lease is awaited, not that it starts on the first
 * code edit.
 */

const NOW = Date.UTC(2026, 10, 29, 12, 0, 0);
const WAITING = "stack dormant: waiting for lease: local 2/2, lan-1 unreachable, cloud lacks jest";

describe("a stack waiting for a lease in status (D21.3, D21.4)", () => {
  it("the waiting line names each pool's state and reads as dormant", () => {
    const line = stackSummaryLine(
      { kind: "waiting", pools: ["local 2/2", "lan-1 unreachable", "cloud lacks jest"] },
      "local, lan-1, cloud",
      ["local full 2/2"],
    );
    expect(line).toBe(WAITING);
    expect(remoteDormant(line)).toBe(true);
    expect(leaseWaitOf(line)).toBe("local 2/2, lan-1 unreachable, cloud lacks jest");
    expect(
      leaseWaitOf("stack dormant: starts on first code edit or squeal run (local)"),
    ).toBeNull();
  });

  it("the unlisted line says a lease is awaited; a plain dormant one is unchanged", () => {
    const text = unlistedText({ remoteState: "dormant", remote: WAITING }, "still starting");
    expect(text).toBe(
      "tests not listed: remote dormant, waiting for a lease (local 2/2, lan-1 unreachable, cloud lacks jest); they run once one is free",
    );
    expect(text).not.toMatch(/first code edit/);
    expect(dormantUnlisted("stack dormant: starts on first code edit or squeal run (local)")).toBe(
      DORMANT_UNLISTED,
    );
  });

  it("status prints it with no listing, and a listing wait settles at once", () => {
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
    writeRemoteSummary(store, wt, WAITING);
    const status = readStatus(repo.main);
    if (!status.available) throw new Error(status.message);
    expect(status.remoteState).toBe("dormant");
    const lines = formatStatus(status, NOW).split("\n");
    expect(lines).toContain(`Remote: ${WAITING}`);
    expect(lines.join("\n")).toMatch(/waiting for a lease \(local 2\/2/);
    const header = { testFilesListed: false } as StatusHeader;
    expect(listingSettled(store, wt, repo.main, header)).toBe(true);
  });
});
