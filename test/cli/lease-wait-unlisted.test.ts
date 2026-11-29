import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { listingOf, unlistedHolds, unlistedText } from "../../src/cli/named-listing.js";
import { notKeyed } from "../../src/cli/retry-unlisted.js";
import { writeRemoteSummary } from "../../src/core/status/remote-status.js";
import type { AbsolutePath, RelativePath } from "../../src/core/types/common.js";
import { appendRevisions, fakeRepo, seedStore } from "../status/helpers.js";

/*
 * Spec 026 D21.4 (row 026-54; coordinator's agreement of 2026-11-29 on
 * request 997bb4d6): while a stack waits for a lease, `status --wait
 * <path>` and `squeal retry` name the wait in their unlisted lines, not
 * "starts on first code edit". A plain dormant remote keeps its wording
 * (`dormant-unlisted.test.ts`).
 */

const WAITING = "stack dormant: waiting for lease: local 2/2, lan-1 unreachable";
const LINE =
  "tests not listed: remote dormant, waiting for a lease (local 2/2, lan-1 unreachable); they run once one is free";

function worktree(summary: string) {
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
  writeRemoteSummary(store, id, summary);
  return { store, id, root: repo.main as AbsolutePath };
}

describe("unlisted lines while a stack waits for a lease (D21.4)", () => {
  it("a named wait's listing names the lease wait and settles once its sync answered", () => {
    const w = worktree(WAITING);
    const listing = listingOf(w.store, w.id, []);
    expect(listing).toEqual({ revision: null, dormant: true, text: LINE });
    expect(unlistedText({ ...listing, forMs: 20_000 } as never)).toBe(`T${LINE.slice(1)}`);
    expect(unlistedHolds(listing ?? undefined, true), "answers at once").toBe(false);
  });

  it("retry's clause names the lease wait", () => {
    const w = worktree(WAITING);
    mkdirSync(join(w.root, "test"), { recursive: true });
    writeFileSync(join(w.root, "test/new.test.ts"), "");
    const rel = "test/new.test.ts" as RelativePath;
    const answer = notKeyed(
      w.store,
      { root: w.root, worktreeId: w.id, rel, shown: rel, given: rel },
      [],
    );
    expect(answer.unlisted).toBe(true);
    expect(answer.text).toContain(`because ${LINE}`);
    expect(answer.text).not.toContain("first code edit");
  });
});
