import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { listingOf, unlistedHolds, unlistedText } from "../../src/cli/named-listing.js";
import { notKeyed } from "../../src/cli/retry-unlisted.js";
import { listingSettled } from "../../src/cli/wait/listing.js";
import { DORMANT_TEXT } from "../../src/core/runner-host/remote/daemon-lane.js";
import { readHeader } from "../../src/core/state/header.js";
import { notCurrentText } from "../../src/core/status/checks.js";
import { writeRemoteSummary } from "../../src/core/status/remote-status.js";
import type { AbsolutePath, RelativePath } from "../../src/core/types/common.js";
import type { StatusHeader } from "../../src/core/types/status.js";
import { appendRevisions, fakeRepo, seedStore } from "../status/helpers.js";

/*
 * Spec 026 D14.6 (row 026-44, repair wave 19.5, defect from row 026-48 case
 * 2a): a dormant worktree with no listing never lists until a wake, so a
 * wait whose paths did not wake it is settled at once, and every unlisted
 * line names the dormant remote, not "still starting". A wait that woke the
 * remote still waits for the listing.
 */

const DORMANT = "Tests not listed: remote dormant (starts on first code edit or squeal run)";

/** A worktree with one revision and no listing; its remote summary `summary`, if any. */
function worktree(summary?: string) {
  const repo = fakeRepo();
  const store = seedStore(repo);
  const id = repo.mainId;
  store.worktrees.upsert({
    id,
    root: repo.main,
    commonDir: repo.commonDir,
    isMain: true,
    registeredAt: 1,
    daemon: null,
  });
  appendRevisions(store, id, 1, { head: null, dirty: true });
  if (summary !== undefined) writeRemoteSummary(store, id, summary);
  return { store, id, root: repo.main as AbsolutePath };
}

describe("waits and lines in a dormant worktree (spec 026 D14.6)", () => {
  it("the named wait's listing is dormant, says so, and holds only until its sync answered", () => {
    const dormant = worktree(`agent37 ${DORMANT_TEXT}`);
    const listing = listingOf(dormant.store, dormant.id, []);
    expect(listing).toEqual({ revision: null, dormant: true });
    expect(unlistedText({ ...listing, forMs: 20_000 } as never)).toBe(DORMANT);
    expect(unlistedHolds(listing ?? undefined, false), "before the sync answered").toBe(true);
    expect(unlistedHolds(listing ?? undefined, true), "this wait did not wake it").toBe(false);

    const starting = worktree();
    const still = listingOf(starting.store, starting.id, []);
    expect(still).toEqual({ revision: null, progress: { listed: 0, queued: 0, running: 0 } });
    expect(unlistedHolds(still ?? undefined, true), "a start waits for its listing").toBe(true);
    expect(unlistedText({ revision: null, forMs: 3_000 })).toContain("Squeal is still starting");
    expect(unlistedHolds(undefined, false)).toBe(false);

    // Woken: the summary no longer says dormant, and the wait holds for the listing.
    const woken = worktree("agent37 agent37:eu:vm:i1: connecting");
    expect(listingOf(woken.store, woken.id, [])).toEqual({
      revision: null,
      progress: { listed: 0, queued: 0, running: 0 },
    });
  });

  it("the edit wait's listing is settled while the remote is dormant", () => {
    const dormant = worktree(`agent37 ${DORMANT_TEXT}`);
    const header = { testFilesListed: false } as StatusHeader;
    expect(listingSettled(dormant.store, dormant.id, dormant.root, header)).toBe(true);
    const starting = worktree();
    expect(listingSettled(starting.store, starting.id, starting.root, header)).toBe(false);
  });

  it("the counts clause names the lease wait while a stack waits for one (spec 026 D21.4)", () => {
    const waiting = {
      revision: 1,
      counts: { current: 0, pending: 0, stale: 0, unknown: 0 },
      testFilesWithoutChecks: { pending: 0, unknown: 0 },
      testFileCounts: { current: 0, pending: 0, stale: 0, unknown: 0 },
      fullSuite: { atCurrentRevision: false, lastCompletedRevision: null },
      testFilesListed: false,
      remoteState: "dormant",
      remoteLeaseWait: "local 2/2, cloud 6/6",
    } satisfies StatusHeader;
    const text = notCurrentText(waiting);
    expect(text).toBe(
      "; tests not listed: remote dormant, waiting for a lease (local 2/2, cloud 6/6); they run once one is free",
    );
    expect(text).not.toMatch(/first code edit/);
    const w = worktree("stack dormant: waiting for lease: local 2/2, cloud 6/6");
    const header = readHeader(w.store, w.id);
    expect([header.remoteState, header.remoteLeaseWait]).toEqual([
      "dormant",
      "local 2/2, cloud 6/6",
    ]);
    expect(readHeader(worktree(`agent37 ${DORMANT_TEXT}`).store, w.id).remoteLeaseWait).toBe(
      undefined,
    );
  });

  it("the counts' and retry's unlisted clauses name the dormant remote", () => {
    const base = {
      revision: 1,
      counts: { current: 0, pending: 0, stale: 0, unknown: 0 },
      testFilesWithoutChecks: { pending: 0, unknown: 0 },
      testFileCounts: { current: 0, pending: 0, stale: 0, unknown: 0 },
      fullSuite: { atCurrentRevision: false, lastCompletedRevision: null },
      testFilesListed: false,
    } satisfies StatusHeader;
    expect(notCurrentText({ ...base, remoteState: "dormant" })).toBe(
      "; tests not listed: remote dormant (starts on first code edit or squeal run)",
    );
    expect(notCurrentText(base)).toBe("; the daemon has not listed this worktree's test files yet");

    const w = worktree(`agent37 ${DORMANT_TEXT}`);
    expect(readHeader(w.store, w.id).remoteState).toBe("dormant");
    mkdirSync(join(w.root, "test"), { recursive: true });
    writeFileSync(join(w.root, "test/new.test.ts"), "");
    const rel = "test/new.test.ts" as RelativePath;
    const answer = notKeyed(
      w.store,
      { root: w.root, worktreeId: w.id, rel, shown: rel, given: rel },
      [],
    );
    expect(answer.unlisted).toBe(true);
    expect(answer.text).toContain(
      "because tests not listed: remote dormant (starts on first code edit or squeal run)",
    );
    expect(answer.text).not.toContain("has not listed");
  });
});
