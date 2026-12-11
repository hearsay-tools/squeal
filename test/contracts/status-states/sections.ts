import { withTestFileFrames } from "../../../src/core/delivery/attribution.js";
import { pendingRetriesOf } from "../../../src/core/retry/pending.js";
import { withRecorded } from "../../../src/core/retry/recorded.js";
import { headerWith } from "../../../src/core/state/header.js";
import { headerPartOf } from "../../../src/core/state/header-part.js";
import { knownFailureCounts } from "../../../src/core/status/checks.js";
import { readStatusFocused } from "../../../src/core/status/focused.js";
import { readHolds } from "../../../src/core/status/holds.js";
import { openRuns } from "../../../src/core/status/open-runs.js";
import { outstandingOf } from "../../../src/core/status/outstanding.js";
import { pendingPhasesOf, pendingTestFilesOf } from "../../../src/core/status/phase-files.js";
import { slowSlotOf } from "../../../src/core/status/slot-holders.js";
import {
  breakdown,
  inheritedSources,
  openCheckpoint,
  openFiles,
} from "../../../src/core/status/snapshot.js";
import { once } from "../../../src/core/status/standing-facts.js";
import { readWorktreeStates } from "../../../src/core/store/status-reads.js";
import { readTransaction } from "../../../src/core/store/store.js";
import type { AbsolutePath, EpochMs, WorktreeId } from "../../../src/core/types/common.js";
import type { LoadNow } from "../../../src/core/types/standing.js";
import type { DaemonLiveness } from "../../../src/core/types/status.js";
import type { Store } from "../../../src/core/types/store.js";

/*
 * Row 032-13: the states sections of `snapshot()` (`src/core/status/snapshot.ts`
 * :192), made by the same functions in the same order, with the daemon view,
 * the host load and the PID namespace given rather than read. Each key of the
 * result is one section; a section `snapshot()` spreads in only sometimes is
 * absent when it would be. `header` is what `headerWith` returns, before
 * `statusIdentity` (row 032-12) is spread over it.
 */

export interface SectionInputs {
  readonly worktreeId: WorktreeId;
  readonly root: AbsolutePath;
  readonly now: EpochMs;
  readonly daemon: DaemonLiveness;
  readonly load: LoadNow;
  /** The namespace `readHolds` compares a recorded harness process with (`pidNamespace`). */
  readonly pidNamespace: string | null;
}

export function statesSections(store: Store, inputs: SectionInputs): Record<string, unknown> {
  return readTransaction(store, () => sections(store, inputs));
}

function sections(store: Store, inputs: SectionInputs): Record<string, unknown> {
  const { worktreeId, root, now, daemon } = inputs;
  const worktree = store.worktrees.get(worktreeId);
  const states = readWorktreeStates(store, worktreeId);
  const keys = store.testFileKeys.list(worktreeId);
  const runs = openRuns(store, worktree, daemon);
  const held = openFiles(runs);
  const holds = readHolds(store, worktree, daemon, now, inputs.pidNamespace);
  let onRequest: ReadonlySet<string> = new Set();
  const header = headerWith(store, worktreeId, keys, (policy, asked) => {
    onRequest = asked;
    return headerPartOf(states, keys, policy, undefined, held, asked);
  });
  const knownFailures = withTestFileFrames(
    store,
    worktreeId,
    withRecorded(store, worktreeId, states.notable, header.revision),
  );
  const load = once(() => inputs.load);
  const retries = pendingRetriesOf(store, keys, load, runs);
  const checkpoint = openCheckpoint(store, worktreeId, daemon);
  const at = worktree?.root ?? root;
  const phases = pendingPhasesOf(states, keys, held);
  const focused = readStatusFocused(store, worktreeId, phases);
  const slowSlot = slowSlotOf(store, worktreeId, at, header, daemon.state === "alive", now);
  const outstanding = outstandingOf(
    store,
    worktreeId,
    at,
    {
      states,
      keys,
      header,
      runs,
      daemon,
      holds,
      slowSlot: slowSlot ?? null,
      ...retries,
      ...checkpoint,
    },
    now,
    load,
  );
  return {
    header,
    ...(holds.length === 0 ? {} : { holds }),
    knownFailures,
    knownFailureCounts: knownFailureCounts(knownFailures),
    inherited: inheritedSources(store, states),
    breakdown: breakdown(states, keys, held, onRequest),
    ...checkpoint,
    ...retries,
    ...(daemon.state === "alive" ? { runsOpen: runs.length } : {}),
    outstanding,
    pendingTestFiles: pendingTestFilesOf(phases, onRequest),
    ...(slowSlot === undefined ? {} : { slowSlot }),
    ...(focused.length === 0 ? {} : { focused }),
  };
}
