import { str } from "../../store/codec.js";
import type { Connection } from "../../store/connection.js";
import type { PruneSlice } from "../../store/prune.js";
import {
  deleteByKey,
  hasIndexes,
  type KeyedRule,
  worktreeIdList,
  worktreeIdsOf,
} from "../../store/prune-keyed.js";
import { vacuum } from "../../store/prune-vacuum.js";
import type { LintPruneCounts, LintPruneOptions, LintPruneReport } from "./types.js";

const DAY_MS = 24 * 60 * 60 * 1000;

/**
 * Spec 017 D6 and D8 after 011 C7 (row 017-42), as the code store's prune
 * (`code/store/prune.ts`): rows of worktrees that are no longer live go,
 * with their `lint-*:<id>` meta and oxlint's cache entry of their root;
 * view entries of consumers no longer registered go; a result goes once it
 * was last used before the retention cutoff and no kept state was judged
 * on it; `checks` rows nothing references go last, then the vacuum.
 */
export function pruneLintStore(conn: Connection, options: LintPruneOptions): LintPruneReport {
  const counts = noLintRemoved();
  for (const slice of pruneLintSlices(conn, options, counts)) slice();
  return { ...counts };
}

export function noLintRemoved(): LintPruneCounts {
  return { worktreesRemoved: 0, viewsRemoved: 0, resultsRemoved: 0, checksRemoved: 0 };
}

/**
 * Per-worktree tables, each with the columns that name one row; `transitions`
 * by its index, so one worktree's rows are read in key order.
 */
const PER_WORKTREE = [
  ["states", ["worktree_id", "check_id"]],
  ["views", ["worktree_id", "session_id", "agent_id", "check_id"]],
  ["transitions", ["worktree_id", "check_id", "id"]],
] as const;

/** The text after a meta key's first `:`. */
const AFTER_PREFIX = "substr(key, instr(key, ':') + 1)";

/**
 * A lint pass's meta key of a worktree that is not live: `lint-<name>:<id>`,
 * or `lint-<name>:<id>:<more>` for another tool's scope (`lintScope`) or a
 * consumer's told mark (`toldKey`). The one parameter is the JSON list of
 * live ids.
 */
const LINT_META_OF_DEAD = `key LIKE 'lint-%:%' AND substr(${AFTER_PREFIX} || ':', 1,
    instr(${AFTER_PREFIX} || ':', ':') - 1) NOT IN (SELECT value FROM json_each(?))`;

/** oxlint's cache entry of a root that is not live (`oxlint.cache:<root>`); the parameter is the live roots. */
const OXLINT_CACHE_OF_DEAD = `key LIKE 'oxlint.cache:%' AND ${AFTER_PREFIX} NOT IN (SELECT value FROM json_each(?))`;

/**
 * A result last used before the cutoff that no kept state was judged on.
 * The state test is a search by `states`' key, one per worktree id; the
 * parameters are the cutoff and the ids `states` holds.
 */
const UNUSED_RESULT = `used_at < ? AND NOT EXISTS (SELECT 1 FROM states s
    WHERE s.worktree_id IN (SELECT value FROM json_each(?)) AND s.check_id = results.check_id
      AND s.judged_key = results.key)`;

/**
 * A check nothing names. Each test is a search: `states` and `transitions`
 * by worktree id and check id (one search per worktree id; the parameters
 * are their ids, read under the lock), `views` by `views_by_check`,
 * `results` by its key.
 */
const UNUSED_CHECK = `NOT EXISTS (SELECT 1 FROM states s
    WHERE s.worktree_id IN (SELECT value FROM json_each(?)) AND s.check_id = checks.id)
  AND NOT EXISTS (SELECT 1 FROM transitions t
    WHERE t.worktree_id IN (SELECT value FROM json_each(?)) AND t.check_id = checks.id)
  AND NOT EXISTS (SELECT 1 FROM views v WHERE v.check_id = checks.id)
  AND NOT EXISTS (SELECT 1 FROM results r WHERE r.check_id = checks.id)`;

/**
 * `pruneLintStore` as slices, each one write transaction of at most
 * `DELETE_BATCH` rows or about `VACUUM_SLICE_MS` of vacuum, for the
 * daemon's `SlicedPrune` (row 011-350). Each rule's rows are found by a
 * read outside the write lock and deleted by key, tested again under it
 * (`deleteByKey`, row 021-33). A dead worktree's rows are deleted only
 * while `relist` still leaves it out, asked under the lock, so a worktree
 * registered meanwhile keeps what it wrote. `counts` fills in as the slices
 * run.
 */
export function* pruneLintSlices(
  conn: Connection,
  options: LintPruneOptions,
  counts: LintPruneCounts,
): Generator<PruneSlice, void, undefined> {
  const cutoff = options.now - options.retentionDays * DAY_MS;
  const relist = options.relist ?? (() => options.worktrees);
  const relistConsumers = options.relistConsumers ?? (() => options.consumers);
  const liveIds = () => JSON.stringify(relist().map((w) => w.id));
  const liveRoots = () => JSON.stringify(relist().map((w) => w.root));
  const liveConsumers = () => JSON.stringify(relistConsumers());
  const rule = (r: KeyedRule) => deleteByKey(conn, r);

  // Row 011-315: the ids found here, so rows a worktree stores after this read stay.
  const dead = conn.read(() =>
    deadWorktrees(
      conn,
      options.worktrees.map((w) => w.id),
    ),
  );
  for (const id of dead) {
    const stillDead = () => (relist().some((w) => w.id === id) ? 0 : 1);
    for (const [table, key] of PER_WORKTREE) {
      yield* rule({
        table,
        key,
        search: "worktree_id = ?",
        searchParams: [id],
        recheck: "worktree_id = ? AND ? = 1",
        recheckParams: () => [id, stillDead()],
      });
    }
  }
  const relisted = new Set(relist().map((w) => w.id));
  counts.worktreesRemoved = dead.filter((id) => !relisted.has(id)).length;
  yield* rule({
    table: "meta",
    key: ["key"],
    search: LINT_META_OF_DEAD,
    searchParams: [liveIds()],
    recheckParams: () => [liveIds()],
  });
  yield* rule({
    table: "meta",
    key: ["key"],
    search: OXLINT_CACHE_OF_DEAD,
    searchParams: [liveRoots()],
    recheckParams: () => [liveRoots()],
  });

  yield* rule({
    table: "views",
    key: PER_WORKTREE[1][1],
    search: `(worktree_id, session_id, agent_id) NOT IN (
       SELECT value ->> 'worktreeId', value ->> 'sessionId', value ->> 'agentId'
       FROM json_each(?))`,
    searchParams: [liveConsumers()],
    recheckParams: () => [liveConsumers()],
    removed: (n) => {
      counts.viewsRemoved += n;
    },
  });

  yield* rule({
    table: "results",
    key: ["check_id", "key"],
    search: UNUSED_RESULT,
    searchParams: [cutoff, conn.read(() => worktreeIdList(conn, "states"))],
    recheckParams: () => [cutoff, worktreeIdList(conn, "states")],
    removed: (n) => {
      counts.resultsRemoved += n;
    },
  });

  // Row 021-33: a rule whose test needs an index the file lacks waits for an opener to make it.
  if (conn.read(() => hasIndexes(conn, "views_by_check"))) {
    yield* rule({
      table: "checks",
      key: ["id"],
      search: `id NOT IN (SELECT check_id FROM states UNION SELECT check_id FROM views
         UNION SELECT check_id FROM transitions UNION SELECT check_id FROM results)`,
      recheck: UNUSED_CHECK,
      recheckParams: () => [worktreeIdList(conn, "states"), worktreeIdList(conn, "transitions")],
      removed: (n) => {
        counts.checksRemoved += n;
      },
    });
  }

  yield* vacuum(conn);
}

/** The worktree ids the per-worktree tables hold that are not in `live`. */
function deadWorktrees(conn: Connection, live: readonly string[]): string[] {
  const kept = new Set(live);
  const found = new Set(
    PER_WORKTREE.flatMap(([table]) => conn.all(worktreeIdsOf(table)).map((row) => str(row, "id"))),
  );
  return [...found].filter((id) => !kept.has(id));
}
