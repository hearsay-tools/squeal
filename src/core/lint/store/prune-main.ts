import type { PruneSlice } from "../../store/prune.js";
import type { AbsolutePath, EpochMs } from "../../types/common.js";
import type { Policy } from "../../types/policy.js";
import type { Store } from "../../types/store.js";
import { isLintStoreOpenFailure, openLintStore } from "./open.js";
import { noLintRemoved } from "./prune.js";
import type { LintPruneCounts, LintPruneOptions, LintPruneReport } from "./types.js";

type MainStore = Pick<Store, "worktrees" | "consumers">;
type PrunePolicy = Pick<Policy, "lint" | "store">;

/**
 * 011 C7 for the lint store (spec 017 D6, D8; row 017-42), after the code
 * store's: the lint store keeps what the main store still names, its
 * worktrees and their registered consumers. `null`, and nothing opened or
 * created, while lint is off or no lint store exists (goal 1).
 */
export function pruneLintStoreAfter(
  main: MainStore,
  commonDir: AbsolutePath,
  policy: PrunePolicy,
  now: EpochMs,
): LintPruneReport | null {
  const counts = noLintRemoved();
  let opened = false;
  const slices = pruneLintSlicesAfter(main, commonDir, policy, now, counts, () => {
    opened = true;
  });
  for (const slice of slices) slice();
  return opened ? { ...counts } : null;
}

/**
 * `pruneLintStoreAfter` as slices, for the daemon's `SlicedPrune`, as
 * `pruneCodeSlicesAfter` (row 011-350). The lint store is opened when the
 * first slice is asked for, and closed when the slices end or their driver
 * stops (`return`); `opened` is told once it opened. No slice while lint is
 * off or no lint store exists.
 */
export function* pruneLintSlicesAfter(
  main: MainStore,
  commonDir: AbsolutePath,
  policy: PrunePolicy,
  now: EpochMs,
  counts: LintPruneCounts,
  opened: () => void = () => {},
): Generator<PruneSlice, void, undefined> {
  const lint = openLintStore(commonDir, policy, { create: false });
  if (isLintStoreOpenFailure(lint)) return;
  opened();
  try {
    yield* lint.pruneSlices(keptBy(main, policy, now), counts);
  } finally {
    lint.close();
  }
}

/** What the main store still names, as the lint prune keeps it. */
function keptBy(main: MainStore, policy: PrunePolicy, now: EpochMs): LintPruneOptions {
  const live = () => main.worktrees.list().map(({ id, root }) => ({ id, root }));
  const liveConsumers = () =>
    live().flatMap((w) => main.consumers.list(w.id).map((r) => r.consumer));
  const worktrees = live();
  const consumers = liveConsumers();
  return {
    now,
    retentionDays: policy.store.retentionDays,
    worktrees,
    consumers,
    // A worktree or consumer registered after this read keeps what it wrote (asked again under the lock).
    relist: live,
    relistConsumers: liveConsumers,
  };
}
