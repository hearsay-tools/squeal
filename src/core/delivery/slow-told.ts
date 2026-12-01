import type { WorktreeId } from "../types/common.js";
import type { Consumer } from "../types/delivery.js";
import type { GroupTierState, SlowTierState } from "../types/status.js";
import { type Store, worktreeMetaKey } from "../types/store.js";
import { readRow, writeRow } from "./session-rows/io.js";
import { CLEAR, defineRow } from "./session-rows/row.js";

/*
 * Task 001-407, decided by the human: a change delivery carries the slow-tier
 * line only when the slow tier's state changed since the consumer was last
 * shown it, at registration, at Stop or in a delivery that carried it. The
 * state is what the slow files' results are: their counts and the
 * revisions the current ones ran at. What the daemon is doing about the
 * pending ones (`activity`) and the Stop policy are not: a file starting to
 * run is no result.
 */

/** `meta` key of the slow-tier state each consumer of a worktree was last shown. */
export function slowToldMetaKey(worktreeId: WorktreeId): string {
  return worktreeMetaKey("slowTierTold", worktreeId);
}

export const slowTierToldRow = defineRow({
  name: "slowTierTold",
  key: slowToldMetaKey,
  parse: (stored): string | null => (typeof stored === "string" ? stored : null),
  stored: (value) => value,
  clear: "write",
  end: { clears: true },
  registration: {
    at: "headed",
    next: ({ header }) => slowTierState(header.slowTier) ?? CLEAR,
  },
  tell: {
    as: "header",
    from: "shown",
    changed: (header, told) => {
      const state = slowTierState(header.slowTier);
      return state !== null && told() !== state ? true : null;
    },
    records: "changed-or-stop",
    next: (header) => slowTierState(header.slowTier) ?? CLEAR,
    part: () => ({ slowTierChanged: true as const }),
  },
});

/** The slow tier's state as one string; `null` without a slow tier. */
export function slowTierState(tier: SlowTierState | undefined): string | null {
  if (tier === undefined) return null;
  return JSON.stringify([
    tier.testFiles,
    tier.current,
    tier.pending,
    tier.notRun,
    tier.currentAt,
    tier.currentUpTo ?? null,
  ]);
}

/** Whether `tier` differs from what `consumer` was last shown; a consumer never shown one reads as changed. */
export function slowTierChanged(
  store: Store,
  consumer: Consumer,
  tier: SlowTierState | undefined,
): boolean {
  const state = slowTierState(tier);
  return state !== null && readRow(store, consumer, slowTierToldRow) !== state;
}

/** Records the slow tier as shown to `consumer`; `undefined` forgets it. Call inside a transaction. */
export function tellSlowTier(store: Store, consumer: Consumer, tier: SlowTierState | undefined) {
  const state = slowTierState(tier);
  writeRow(store, consumer, slowTierToldRow, state === null ? CLEAR : state);
}

/*
 * Row 019-16 (spec 019 D6): the configured groups' lines are told under their
 * own key, so a consumer's slow-tier record is as before. Absent without a
 * `checks` key: nothing is written. Row 005-91 (b): a group line went out
 * whenever a count moved (the `browser:` line was in 346 of 1,081 cezar
 * messages); now only when a group's kind changes (`groupKind`). A failure
 * says itself in its own FAIL block and adds no group line. The slow-tier
 * line keeps its rule above.
 */

/** A group's kind: what its line tells the agent to do, which a moving count does not change. */
export type GroupKind = "current" | "waiting" | "queued" | "not run";

/**
 * `current` with every listed file current (or none listed), `queued`
 * with any pending file a request queued (row 023-67, X2: the line no
 * longer asks for `squeal run <group>`), `waiting` with any other pending,
 * else `not run`.
 */
export function groupKind(
  group: Pick<GroupTierState, "testFiles" | "current" | "pending" | "requested">,
): GroupKind {
  if (group.current >= group.testFiles) return "current";
  if (group.pending > 0 && (group.requested ?? 0) > 0) return "queued";
  return group.pending > 0 ? "waiting" : "not run";
}

/** `meta` key of the groups' state each consumer of a worktree was last shown. */
export function groupsToldMetaKey(worktreeId: WorktreeId): string {
  return worktreeMetaKey("groupTiersTold", worktreeId);
}

export const groupTiersToldRow = defineRow({
  name: "groupTiersTold",
  key: groupsToldMetaKey,
  parse: (stored): string | null => (typeof stored === "string" ? stored : null),
  stored: (value) => value,
  clear: "write",
  end: { left: "row 005-138" },
  registration: {
    at: "headed",
    next: ({ header }) => groupTiersState(header.groupTiers) ?? CLEAR,
  },
  tell: {
    as: "header",
    from: "shown",
    changed: (header, told) => {
      if (header.groupTiers === undefined) return null;
      const seen = toldKinds(told());
      const names = header.groupTiers
        .filter((g) => seen.get(g.name) !== groupKind(g))
        .map((g) => g.name);
      return names.length > 0 ? names : null;
    },
    records: "changed-or-stop",
    next: (header) => groupTiersState(header.groupTiers) ?? CLEAR,
    part: (names) => ({ groupTiersChanged: names }),
  },
});

/** The groups' kinds as one string, each by name (`groupKind`); `null` without groups. */
export function groupTiersState(groups: readonly GroupTierState[] | undefined): string | null {
  if (groups === undefined) return null;
  return JSON.stringify(groups.map((group) => [group.name, groupKind(group)]));
}

/**
 * The names of the groups whose kind differs from what `consumer` was last shown (review
 * 0.1.527, B1: one flag for every group sent an unchanged group's line again when another
 * changed kind). A group never shown, and every group for a value an older version stored,
 * reads as changed.
 */
export function changedGroups(
  store: Store,
  consumer: Consumer,
  groups: readonly GroupTierState[] | undefined,
): string[] {
  if (groups === undefined) return [];
  const told = toldKinds(readRow(store, consumer, groupTiersToldRow));
  return groups.filter((g) => told.get(g.name) !== groupKind(g)).map((g) => g.name);
}

/** The kinds a stored value holds by group name; none for no value or one of another shape. */
function toldKinds(stored: unknown): Map<string, string> {
  if (typeof stored !== "string") return new Map();
  try {
    const value: unknown = JSON.parse(stored);
    if (!Array.isArray(value)) return new Map();
    return new Map(
      value.flatMap((entry): [string, string][] =>
        Array.isArray(entry) && typeof entry[0] === "string" && typeof entry[1] === "string"
          ? [[entry[0], entry[1]]]
          : [],
      ),
    );
  } catch {
    return new Map();
  }
}

/** Records the groups as shown to `consumer`; `undefined` forgets them. Call inside a transaction. */
export function tellGroupTiers(
  store: Store,
  consumer: Consumer,
  groups: readonly GroupTierState[] | undefined,
) {
  const state = groupTiersState(groups);
  writeRow(store, consumer, groupTiersToldRow, state === null ? CLEAR : state);
}
