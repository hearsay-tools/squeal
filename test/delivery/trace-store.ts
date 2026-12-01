import { vi } from "vitest";
import { markScanned } from "../../src/core/daemon/bootstrapped.js";
import type { Connection } from "../../src/core/store/connection.js";
import { connectionOf, createStore, storePathsOf } from "../../src/core/store/store.js";
import type { EpochMs, WorktreeId } from "../../src/core/types/common.js";
import type { StatusHeader } from "../../src/core/types/status.js";
import {
  type Store,
  WORKTREE_META_ROWS,
  type WorktreeMetaRow,
  worktreeMetaKey,
} from "../../src/core/types/store.js";

const META_PREFIXES: readonly (readonly [WorktreeMetaRow, string])[] = (
  Object.entries(WORKTREE_META_ROWS) as [WorktreeMetaRow, { readonly prefix: string }][]
)
  .map(([name, { prefix }]) => [name, prefix] as const)
  .sort((a, b) => b[1].length - a[1].length);

const META_ROWS: readonly WorktreeMetaRow[] = (
  Object.keys(WORKTREE_META_ROWS) as WorktreeMetaRow[]
).sort();

function metaRowName(key: string): string {
  for (const [name, prefix] of META_PREFIXES) {
    if (key.startsWith(prefix)) return name;
  }
  return key;
}

function parseMetaValue(raw: string): unknown {
  try {
    return JSON.parse(raw);
  } catch {
    return raw;
  }
}

export interface TracedStore {
  readonly store: Store;
  readonly trace: string[];
  /** Between `watchClock()` and the returned `stop()`, each `Date.now()` appends `"Date.now"`. */
  readonly watchClock: () => () => void;
}

function createWatchClock(trace: string[]): () => () => void {
  return () => {
    const original = Date.now;
    const spy = vi.spyOn(Date, "now").mockImplementation(() => {
      trace.push("Date.now");
      return original.call(Date);
    });
    let restored = false;
    return () => {
      if (restored) return;
      restored = true;
      spy.mockRestore();
    };
  };
}

const STATEMENT_METHODS = new Set<string | symbol>(["run", "get", "all"]);

function sqlLine(sql: string): string {
  const verb = /^\s*([A-Za-z]+)/.exec(sql)?.[1]?.toLowerCase() ?? "sql";
  const table =
    /\b(?:FROM|INTO|UPDATE(?:\s+OR\s+[A-Z]+)?)\s+["`[]?([A-Za-z_][A-Za-z0-9_]*)/i.exec(sql)?.[1] ??
    "?";
  return `sql ${verb} ${table}`;
}

function wrapConnection(conn: Connection, trace: string[], inRepo: () => boolean): Connection {
  return new Proxy(conn, {
    get(target, prop) {
      const value = Reflect.get(target, prop, target);
      if (typeof value !== "function") return value;
      if (STATEMENT_METHODS.has(prop)) {
        return (sql: string, ...params: unknown[]) => {
          if (!inRepo()) trace.push(sqlLine(sql));
          return (value as (...args: unknown[]) => unknown).call(target, sql, ...params);
        };
      }
      return (...args: unknown[]) => (value as (...args: unknown[]) => unknown).apply(target, args);
    },
  });
}

function wrapRepo<T extends object>(
  name: string,
  repo: T,
  trace: string[],
  onEnter?: () => void,
  onExit?: () => void,
): T {
  return new Proxy(repo, {
    get(target, method, receiver) {
      const value = Reflect.get(target, method, receiver);
      if (typeof value !== "function") return value;
      return (...args: unknown[]) => {
        const line =
          name === "meta" && typeof args[0] === "string"
            ? `meta.${String(method)} ${metaRowName(args[0])}`
            : `${name}.${String(method)}`;
        trace.push(line);
        onEnter?.();
        try {
          return value.apply(target, args);
        } finally {
          onExit?.();
        }
      };
    },
  });
}

function wrapTransaction(original: Store["transaction"], trace: string[]): Store["transaction"] {
  return <T>(fn: () => T): T => {
    trace.push("begin");
    let committed = false;
    try {
      const out = original(fn);
      committed = true;
      return out;
    } finally {
      trace.push(committed ? "commit" : "rollback");
    }
  };
}

/**
 * `store` with every repo call, `meta` row access, `transaction` boundary and
 * direct connection statement outside a repo call appended in order to `trace`.
 *
 * `connectionOf(store)` looks up `store` by identity in a module-private
 * `WeakMap`, so a `Proxy` around `store` fails `statesToSeed`/`seedView`/
 * `relevantStates`. For an `openStore` instance, we build a peer `Store` on a
 * wrapped `Connection` (which registers it in that `WeakMap`) and replace
 * every repo on that peer with one generic `Proxy`, leaving the caller's
 * `store` untouched for setup and `metaRows`.
 */
export function traced(store: Store, trace: string[] = []): TracedStore {
  const watchClock = createWatchClock(trace);
  const paths = storePathsOf(store);
  if (paths !== null) {
    let repoDepth = 0;
    const enterRepo = () => {
      repoDepth++;
    };
    const exitRepo = () => {
      repoDepth--;
    };
    const wrappedConn = wrapConnection(connectionOf(store), trace, () => repoDepth > 0);
    const peer = createStore(wrappedConn, store.schemaVersion, paths);
    const mutable = peer as unknown as Record<string, unknown>;
    for (const key of Object.keys(peer)) {
      const value = mutable[key];
      if (key === "transaction") {
        mutable[key] = wrapTransaction(peer.transaction, trace);
      } else if (typeof value === "object" && value !== null) {
        mutable[key] = wrapRepo(key, value, trace, enterRepo, exitRepo);
      }
    }
    return { store: peer, trace, watchClock };
  }

  const proxy = new Proxy(store, {
    get(target, property, receiver) {
      if (property === "transaction") {
        return wrapTransaction(target.transaction.bind(target), trace);
      }
      const value = Reflect.get(target, property, receiver);
      return typeof value === "object" && value !== null && typeof property === "string"
        ? wrapRepo(property, value, trace)
        : value;
    },
  });
  return { store: proxy, trace, watchClock };
}

/** A clock that appends `now` to `trace` and advances 1 ms per reading. */
export function tracedClock(start: EpochMs, trace: string[] = []): () => EpochMs {
  let current = start;
  return () => {
    trace.push("now");
    return current++;
  };
}

/** Every `meta` row currently stored for `worktreeId`, JSON-parsed where valid. */
export function metaRows(store: Store, worktreeId: WorktreeId): Record<string, unknown> {
  const rows: Record<string, unknown> = {};
  for (const row of META_ROWS) {
    const raw = store.meta.get(worktreeMetaKey(row, worktreeId));
    if (raw !== null) rows[row] = parseMetaValue(raw);
  }
  return rows;
}

/** Parses a pipe- and newline-delimited trace literal into the expected call list. */
export function calls(text: string): string[] {
  return text
    .split(/\n|\|/)
    .map((entry) => entry.trim())
    .filter((entry) => entry.length > 0);
}

/** A deterministic live daemon at `at`, avoiding `Date.now()` in `liveDaemon`. */
export function liveDaemonAt(
  store: Store,
  worktreeId: WorktreeId,
  at: EpochMs,
  { scanned = true, startedAt = 1 }: { scanned?: boolean; startedAt?: EpochMs } = {},
): void {
  if (store.worktrees.get(worktreeId) === null) {
    store.worktrees.upsert({
      id: worktreeId,
      root: `/repo/${worktreeId}`,
      commonDir: "/repo/.git",
      isMain: true,
      registeredAt: 1,
      daemon: null,
    });
  }
  store.worktrees.setDaemon(worktreeId, {
    socketPath: "/run/squeal.sock",
    startedAt,
    heartbeatAt: at,
    heartbeatIntervalMs: 3_600_000,
    squealVersion: "0.0.0-test",
    token: "live",
  });
  if (scanned) markScanned(store, worktreeId, startedAt);
}

/** The empty `StatusHeader` baseline, merged with per-case overrides for strict `toEqual`. */
export function emptyHeader(overrides: Partial<StatusHeader> = {}): StatusHeader {
  return {
    revision: 0,
    changedPaths: [],
    counts: { current: 0, pending: 0, stale: 0, unknown: 0 },
    fileLevelCounts: { current: 0, pending: 0, stale: 0, unknown: 0 },
    testFileCounts: { current: 0, pending: 0, stale: 0, unknown: 0 },
    testFilesByPhase: { queued: 0, running: 0 },
    testsByPhase: { queued: 0, running: 0 },
    testFilesWithoutChecks: { pending: 0, unknown: 0 },
    testFilesListed: false,
    inheritedCount: 0,
    inheritedFileLevelCount: 0,
    refinedRevision: null,
    runnerPartPending: false,
    fullSuite: { lastCompletedRevision: null, atCurrentRevision: false },
    daemon: { state: "down", since: null },
    ...overrides,
  };
}
