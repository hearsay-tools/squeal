import type { SyncState } from "../../src/cli/status-sync.js";
import { heldAsFiles, heldAsVerdict } from "../../src/cli/status-wait-ask.js";
import {
  readClasses,
  readVerdict,
  resultCode,
  selectionResult,
  verdictCode,
} from "../../src/cli/verdict.js";
import { buildSnapshotWithReads } from "../../src/core/status/snapshot.js";
import { readNamedFiles } from "../../src/core/status/standing.js";
import { NOW } from "../cli/status-wait-fixture.js";
import type { Expected, VerdictCase } from "./types.js";

/*
 * Adapter over today's verdict functions (row 011-475): composes them exactly
 * as `readOnce` (`src/cli/wait/snapshot.ts:108-171`) and the last read of the
 * named wait (`src/cli/wait/named.ts:240-262`) do. Row 011-476 adds a second
 * adapter over `src/core/verdict/` and runs the same table against both.
 */

export function today(c: VerdictCase): Expected {
  const { repo, store } = c.seed();
  const id = repo.mainId;
  const held = c.held === undefined ? c.selected : c.held;
  const fixed = c.fixed ?? true;
  const untaken = c.untaken ?? [];
  const poll = readClasses(store, id, held, fixed);
  const { snapshot, reads } = buildSnapshotWithReads(store, repo.main, NOW);
  const rawVerdict = readVerdict(store, id, held, fixed, reads);
  const verdict = heldAsVerdict(rawVerdict, untaken);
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
  const files = heldAsFiles(standings, untaken);
  const sync: SyncState = c.sync ?? {
    state: "synced",
    revision: verdict.revision,
    incarnation: null,
  };
  const result = selectionResult({
    outcome: c.outcome ?? "settled",
    verdict,
    sync,
    ...(c.snapshot === true ? { snapshot: true } : {}),
    ...(c.lapsed === true ? { lapsed: true } : {}),
    ...(c.lapseCovered === true ? { lapseCovered: true } : {}),
    ...(c.focusFailed === true ? { focusFailed: true } : {}),
    unmatched: c.unmatched ?? 0,
    notRun: c.notRun ?? 0,
    ...(c.pendingDiscovery === undefined ? {} : { pendingDiscovery: c.pendingDiscovery }),
  });
  return {
    files: files.map((f) => ({
      path: f.testFile.path,
      state: f.state,
      ...(f.verdict === undefined ? {} : { verdict: f.verdict }),
      ...(f.standing === undefined ? {} : { standing: f.standing.kind }),
    })),
    counts: JSON.stringify(verdict),
    pollCounts: JSON.stringify(poll),
    result: result.result === "none" ? `none: ${result.reason}` : result.result,
    code: resultCode(result),
    verdictCode: verdictCode(verdict),
  };
}
