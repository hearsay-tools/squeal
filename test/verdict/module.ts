import type { SyncState } from "../../src/cli/status-sync.js";
import { heldAsFiles, heldAsVerdict } from "../../src/cli/status-wait-ask.js";
import { passReached } from "../../src/cli/wait/synced.js";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import { buildSnapshotWithReads } from "../../src/core/status/snapshot.js";
import { type NamedFile, readNamedFiles } from "../../src/core/status/standing.js";
import type { ReadEnd } from "../../src/core/types/verdict.js";
import {
  codeOf,
  countsOf,
  resultCode,
  resultOf,
  verdictOf,
} from "../../src/core/verdict/decide.js";
import { readingOf, readSelected } from "../../src/core/verdict/reads.js";
import { NOW } from "../cli/status-wait-fixture.js";
import type { Expected, VerdictCase } from "./types.js";

/*
 * Adapter over `src/core/verdict/` directly (row 011-476): runs the same
 * `CASES` table as `today.ts`, calling `readSelected`, `countsOf`, `readingOf`,
 * and `verdictOf`. The untaken rewrite stays `heldAsFiles` and `heldAsVerdict`
 * in both adapters until row 011-477 moves it.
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
  const decided = verdictOf(reading, end);
  const counts = untaken.length === 0 ? decided.counts : heldAsVerdict(decided.counts, untaken);
  const result = untaken.length === 0 ? decided.result : resultOf(counts, end);
  const code = untaken.length === 0 ? decided.code : resultCode(result);
  const listed = c.selected ?? reads.keys.map((row) => row.testFile);
  const standings = readNamedFiles(
    store,
    id,
    repo.main,
    listed,
    snapshot.daemon,
    NOW,
    undefined,
    reads,
  );
  const standingById = new Map(standings.map((s) => [testFileId(s.testFile), s]));
  const combined: NamedFile[] = decided.files.map((f) => {
    const s = standingById.get(testFileId(f.testFile));
    return {
      testFile: f.testFile,
      state: f.state,
      ...(f.verdict === undefined ? {} : { verdict: f.verdict }),
      ...(s?.pending === undefined ? {} : { pending: s.pending }),
      ...(s?.unknown === undefined ? {} : { unknown: s.unknown }),
      ...(s?.standing === undefined ? {} : { standing: s.standing }),
      ...(s?.end === undefined ? {} : { end: s.end }),
    };
  });
  const files = heldAsFiles(combined, untaken);
  return {
    files: files.map((f) => ({
      path: f.testFile.path,
      state: f.state,
      ...(f.verdict === undefined ? {} : { verdict: f.verdict }),
      ...(f.standing === undefined ? {} : { standing: f.standing.kind }),
    })),
    counts: JSON.stringify(counts),
    pollCounts: JSON.stringify(poll),
    result: result.result === "none" ? `none: ${result.reason}` : result.result,
    code,
    verdictCode: codeOf(counts),
  };
}

function leftOutIds(c: VerdictCase): ReadonlySet<string> | undefined {
  if (c.held === undefined || c.selected === null || c.held === null) return undefined;
  const heldIds = new Set(c.held.map(testFileId));
  return new Set(c.selected.map(testFileId).filter((fid) => !heldIds.has(fid)));
}
