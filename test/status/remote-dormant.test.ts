import { describe, expect, it } from "vitest";
import { DORMANT_TEXT } from "../../src/core/runner-host/remote/daemon-lane.js";
import { formatStatus } from "../../src/core/status/format-status.js";
import {
  DORMANT_UNLISTED,
  remoteDormant,
  unlistedText,
  writeRemoteSummary,
} from "../../src/core/status/remote-status.js";
import { readStatus } from "../../src/core/status/snapshot.js";
import { appendRevisions, fakeRepo, seedStore } from "./helpers.js";

/*
 * Spec 026 D14.6, D17.1 (row 026-44): a dormant remote is named in status.
 * A worktree with no listing of its own says why its tests are not listed
 * instead of "still starting", and never borrows another worktree's list;
 * `--json` carries `remoteState: "dormant"`.
 */

const NOW = Date.UTC(2026, 10, 28, 12, 0, 0);
const SUMMARY = `agent37 ${DORMANT_TEXT}`;

describe("a dormant remote in status (spec 026 D14.6)", () => {
  it("the unlisted line names the dormant remote; a listing failure still wins", () => {
    expect(unlistedText({ remoteState: "dormant" }, "still starting")).toBe(DORMANT_UNLISTED);
    expect(DORMANT_UNLISTED).toBe(
      "tests not listed: remote dormant (starts on first code edit or squeal run)",
    );
    expect(unlistedText({}, "still starting")).toBe("still starting");
    expect(
      unlistedText({ remoteState: "dormant", listingFailed: "boom" }, "still starting"),
    ).toContain("could not list");
    expect(remoteDormant(SUMMARY)).toBe(true);
    expect(remoteDormant("agent37 agent37:eu:vm:i1: awake; background runs of vitest")).toBe(false);
    expect(remoteDormant(undefined)).toBe(false);
  });

  it("status prints the Remote line and --json carries remoteState", () => {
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
    writeRemoteSummary(store, wt, SUMMARY);
    const status = readStatus(repo.main);
    if (!status.available) throw new Error(status.message);
    expect(status.remote).toBe(SUMMARY);
    expect(JSON.parse(JSON.stringify(status)).remoteState).toBe("dormant");
    expect(formatStatus(status, NOW).split("\n")).toContain(`Remote: ${SUMMARY}`);

    writeRemoteSummary(store, wt, "agent37 agent37:eu:vm:i1: awake");
    const awake = readStatus(repo.main);
    if (!awake.available) throw new Error(awake.message);
    expect(awake.remoteState).toBeUndefined();
  });
});
