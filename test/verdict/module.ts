import type { SyncState } from "../../src/cli/status-sync.js";
import { passReached } from "../../src/cli/wait/synced.js";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import { buildSnapshotWithReads } from "../../src/core/status/snapshot.js";
import { readNamedFiles } from "../../src/core/status/standing.js";
import type { ReadEnd } from "../../src/core/types/verdict.js";
import { codeOf, countsOf, verdictOf } from "../../src/core/verdict/decide.js";
import { readingOf, readSelected } from "../../src/core/verdict/reads.js";
import { NOW } from "../cli/status-wait-fixture.js";
import type { Expected, VerdictCase } from "./types.js";

/*
 * Adapter over `src/core/verdict/` directly (rows 011-476, 011-477): runs every
 * case of `CASES` through `readSelected`, `countsOf`, `readingOf`, `verdictOf`,
 * and `readNamedFiles(..., answers)`.
 */

export function throughModule(c: VerdictCase): Expected {
  const { repo, store } = c.seed();
  const id = repo.mainId;
  const held = c.held === undefined ? c.selected : c.held;
  const fixed = c.fixed ?? true;
  const untaken = c.untaken ?? [];
  const poll = countsOf(readSelected(store, id, held, fixed));
  const { snapshot, reads } = buildSnapshotWithReads(store, repo.main, NOW);
  const leftOut = leftOutIds(c);
  const reading = readingOf(store, id, reads, c.selected, fixed, leftOut);
  const sync: SyncState = c.sync ?? {
    state: "synced",
    revision: reading.revision,
    incarnation: null,
  };
  const end: ReadEnd = {
    outcome: c.outcome ?? "settled",
    passReached: passReached(sync, reading.revision, c.snapshot !== true),
    ...(c.lapsed === true ? { lapsed: true } : {}),
    ...(c.lapseCovered === true ? { lapseCovered: true } : {}),
    ...(c.focusFailed === true ? { focusFailed: true } : {}),
    unmatched: c.unmatched ?? 0,
    notRun: c.notRun ?? 0,
    ...(c.pendingDiscovery === undefined ? {} : { pendingDiscovery: c.pendingDiscovery }),
  };
  const untakenIds =
    untaken.length === 0 ? undefined : new Set(untaken.map((e) => testFileId(e.testFile)));
  const decided = verdictOf(reading, end, untakenIds);
  const listed = c.selected ?? reads.keys.map((row) => row.testFile);
  const files = readNamedFiles(
    store,
    id,
    repo.main,
    listed,
    snapshot.daemon,
    NOW,
    undefined,
    reads,
    decided.files,
  );
  return {
    files: files.map((f) => ({
      path: f.testFile.path,
      state: f.state,
      ...(f.verdict === undefined ? {} : { verdict: f.verdict }),
      ...(f.standing === undefined ? {} : { standing: f.standing.kind }),
    })),
    counts: JSON.stringify(decided.counts),
    pollCounts: JSON.stringify(poll),
    result:
      decided.result.result === "none" ? `none: ${decided.result.reason}` : decided.result.result,
    code: decided.code,
    verdictCode: codeOf(decided.counts),
  };
}

function leftOutIds(c: VerdictCase): ReadonlySet<string> | undefined {
  if (c.held === undefined || c.selected === null || c.held === null) return undefined;
  const heldIds = new Set(c.held.map(testFileId));
  return new Set(c.selected.map(testFileId).filter((fid) => !heldIds.has(fid)));
}
