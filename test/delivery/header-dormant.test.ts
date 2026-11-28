import { describe, expect, it } from "vitest";
import { dormantText, headerLines } from "../../src/core/delivery/header.js";
import { DORMANT_TEXT } from "../../src/core/runner-host/remote/daemon-lane.js";
import { readHeader } from "../../src/core/state/header.js";
import { writeRemoteSummary } from "../../src/core/status/remote-status.js";
import type { StatusHeader } from "../../src/core/types/status.js";
import { appendRevisions, fakeRepo, seedStore } from "../status/helpers.js";

/*
 * Spec 026 D14.6 (row 026-44): a hook's header in a dormant worktree with
 * no listing of its own says the tests are not listed because the remote is
 * dormant, in place of "Squeal is still starting", in the registration's
 * full form and in the news form. The header reads the state only while the
 * files are not listed; a listed worktree keeps its counts.
 */

const ALIVE = { state: "alive", lastHeartbeatAt: 0 } as const;
const header: StatusHeader = {
  revision: 0,
  counts: { current: 0, pending: 0, stale: 0, unknown: 0 },
  testFilesWithoutChecks: { pending: 0, unknown: 0 },
  fullSuite: { atCurrentRevision: false, lastCompletedRevision: null },
  testFilesListed: false,
  daemon: ALIVE,
};
const LINE = `Revision 0: ${dormantText("squeal")}`;

describe("a hook's header in a dormant worktree (spec 026 D14.6)", () => {
  it("says the remote is dormant, not still starting, in both forms", () => {
    const dormant = { ...header, remoteState: "dormant" as const };
    expect(headerLines(dormant, "squeal", "full")).toEqual([LINE]);
    expect(headerLines(dormant, "squeal", "news")).toEqual([LINE]);
    expect(LINE).toContain(
      "Tests not listed: remote dormant (starts on first code edit or squeal run).",
    );
    expect(LINE).not.toContain("still starting");
    expect(headerLines(header, "squeal", "full")[0]).toContain("Squeal is still starting");
  });

  it("readHeader carries remoteState while unlisted and the summary says dormant", () => {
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
    expect(readHeader(store, wt).remoteState).toBeUndefined();
    writeRemoteSummary(store, wt, `agent37 ${DORMANT_TEXT}`);
    const read = readHeader(store, wt);
    expect(read.testFilesListed).toBe(false);
    expect(read.remoteState).toBe("dormant");
    expect(headerLines(read, "squeal", "full")[0]).toContain("remote dormant");
    writeRemoteSummary(store, wt, "agent37 agent37:eu:vm:i1: awake");
    expect(readHeader(store, wt).remoteState).toBeUndefined();
  });
});
