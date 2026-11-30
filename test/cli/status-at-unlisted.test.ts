import { describe, expect, it } from "vitest";
import { proofWords } from "../../src/cli/proof-side-words.js";
import { listingOutage } from "../../src/cli/remote-outage-text.js";
import {
  dormantWhy,
  PROOF_RETRY,
  RUN_RETRY,
  unlistedWhy,
} from "../../src/cli/status-at-unlisted.js";
import { daemonFacts } from "../../src/core/commit-side/daemon.js";
import { decide } from "../../src/core/commit-side/side.js";
import { appendNote } from "../../src/core/notes.js";
import { DORMANT_TEXT } from "../../src/core/runner-host/remote/summary.js";
import { writeRemoteSummary } from "../../src/core/status/remote-status.js";
import type { EpochMs, RevisionNumber, WorktreeId } from "../../src/core/types/common.js";
import type { NotRunReason } from "../../src/core/types/not-run.js";
import { NOW, ref, repoWith } from "./status-wait-fixture.js";

/*
 * Row 023-94 (issue #329; spec 026 D14.6, D21.4, row 026-31): why a commit
 * daemon whose listing never completed lists nothing, read from what it
 * stored: a dormant remote, a stack waiting for a lease, a remote refused
 * or lost under `whenLost: "not-run"`, each with the retry. A completed
 * listing, or nothing recorded, gives none: the caller keeps its own text.
 */

const SINCE = "2026-11-24T20:06:21.678Z";
const LEASE = "stack dormant: waiting for lease: local 2/2";
const REFUSED_SUMMARY =
  "command cmd:lan-1: refused (degraded disk: 12 MB/s); background and edit runs of vitest; planning remote; environment match-local";
const REFUSED_LISTING =
  'runner testFiles failed: remote cmd:lan-1 refused: degraded disk: 12 MB/s; not planned here (whenLost "not-run")';
const REFUSED_LISTING_NOT_RUN: NotRunReason = {
  kind: "not-planned",
  remote: "cmd:lan-1",
  state: "refused",
  why: "degraded disk: 12 MB/s",
};
const LOST_SUMMARY =
  "command cmd:lan-1: unreachable (the host ended); background and edit runs of vitest; planning remote; environment match-local";
const LOST_NOTE = `remote cmd:lan-1 unreachable since ${SINCE} (the host ended); 3 files not run`;
const NOT_RUN = 'nothing runs here in its place (whenLost "not-run")';

/** A commit daemon's worktree; `listed`: it listed one test file, else none. */
function daemon(
  listed: boolean,
  summary?: string,
  notes: readonly (readonly [string, string] | readonly [string, string, NotRunReason])[] = [],
) {
  const { repo, store } = repoWith([], listed ? ["src/c.test.ts"] : []);
  const id = repo.mainId as WorktreeId;
  if (summary !== undefined) writeRemoteSummary(store, id, summary);
  for (const [topic, text, notRun] of notes)
    appendNote(store, id, {
      at: NOW as EpochMs,
      revision: 4 as RevisionNumber,
      text,
      topic,
      ...(notRun === undefined ? {} : { notRun }),
    });
  return { store, id };
}

describe("why a commit daemon lists nothing (row 023-94)", () => {
  it("names a dormant remote and a lease wait with the retry", () => {
    const dormant = daemon(false, `agent37 ${DORMANT_TEXT}`);
    // A code edit and squeal run never reach a commit daemon: the retry alone says what wakes it.
    expect(unlistedWhy(dormant.store, dormant.id, RUN_RETRY)).toBe(
      "tests not listed: remote dormant; run the same squeal status --at --run again to wake it",
    );
    expect(dormantWhy(dormant.store, dormant.id, PROOF_RETRY)).toBe(
      "tests not listed: remote dormant; run the same squeal proof again to wake it",
    );
    const lease = daemon(false, LEASE);
    expect(dormantWhy(lease.store, lease.id, PROOF_RETRY)).toBe(
      "tests not listed: remote dormant, waiting for a lease (local 2/2); they run once one is free; " +
        "run the same squeal proof again to wake it",
    );
  });

  it("names a remote refused or lost with the retry", () => {
    const refused = daemon(false, REFUSED_SUMMARY, [
      ["daemon", REFUSED_LISTING, REFUSED_LISTING_NOT_RUN],
    ]);
    expect(unlistedWhy(refused.store, refused.id, RUN_RETRY)).toBe(
      `tests not listed: remote cmd:lan-1 refused (degraded disk: 12 MB/s); ${NOT_RUN}; ${RUN_RETRY}`,
    );
    const lost = daemon(false, LOST_SUMMARY, [["remote-lane", LOST_NOTE]]);
    expect(unlistedWhy(lost.store, lost.id, RUN_RETRY)).toBe(
      `tests not listed: remote cmd:lan-1 unreachable since ${SINCE} (the host ended); ${NOT_RUN}; ${RUN_RETRY}`,
    );
  });

  it("gives none once the listing completed, or with nothing recorded", () => {
    const listed = daemon(true, LEASE);
    expect(unlistedWhy(listed.store, listed.id, RUN_RETRY)).toBeNull();
    const none = daemon(false);
    expect(unlistedWhy(none.store, none.id, RUN_RETRY)).toBeNull();
  });

  it("proof's blocked file reads the lease wait, not no runner lists it; a listed daemon's keeps it", () => {
    const unlistedReason = (d: ReturnType<typeof daemon>) => {
      const facts = daemonFacts(d.store, {
        commit: "0123abcde",
        asked: {
          root: null,
          setup: { phase: "ready" },
          asks: [],
          files: [],
          pending: new Set(),
          problems: [],
          groupOf: () => "",
        },
        treeId: d.id,
        rows: [],
        inCommit: () => true,
        outageOf: listingOutage,
        setupCovers: "every file",
        waited: false,
      });
      const side = proofWords(decide(facts.side, facts.file(ref("src/new.test.ts"))), {
        commit: "0123abcde",
      });
      return side.end.end === "unknown" ? side.end.reason : "";
    };
    const lease = daemon(false, LEASE);
    expect(unlistedReason(lease)).toBe(
      "its commit daemon at 0123abcde: tests not listed: remote dormant, waiting for a lease (local 2/2); " +
        "they run once one is free; run the same squeal proof again to wake it",
    );
    const listed = daemon(true, LEASE);
    expect(unlistedReason(listed)).toBe("no runner lists it at 0123abcde");
  });
});
