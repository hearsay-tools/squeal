import type { DatabaseSync } from "node:sqlite";
import type { Connection } from "../../store/connection.js";
import type { LintStore, LintStoreOpenFailure } from "../store/types.js";

/**
 * Spec 025 D19 (row 025-56): one `lint.sqlite` connection for a daemon's
 * lint passes, one per tool (017 D11). Each pass held its own before, so a
 * daemon linting with two tools kept two page caches of one file. The
 * passes run on the daemon's main thread and every lint store transaction
 * is synchronous, so two passes never interleave inside one.
 *
 * The first pass that needs the store opens it; the last that gives it
 * back closes it. A pass's view closes as a give, so the other passes keep
 * the connection. A failed open is no connection: the next pass to need the
 * store opens it again.
 */
export interface LintStoreShare {
  /**
   * The shared store for `user`, opened with `open` when no pass holds it.
   * `open` passes `connection` to `openLintStore`, so the share's owner sees
   * the connection made (`LintStoreShareOptions.connection`).
   */
  take(
    user: object,
    open: (
      connection: ((db: DatabaseSync) => Connection) | undefined,
    ) => LintStore | LintStoreOpenFailure,
  ): LintStore | LintStoreOpenFailure;
  /**
   * The shared store for `user` only while a pass holds it open, else `null`:
   * oxlint's config cache (spec 026 D3) reads and writes through the
   * passes' connection and never opens one of its own (review 0.1.788 B2).
   * Its view's `close` gives it back as a pass's does.
   */
  join(user: object): LintStore | null;
  /** `user` is done with the store: the connection closes once no pass holds it. */
  give(user: object): void;
}

export interface LintStoreShareOptions {
  /** Makes the connection of each store the share opens. Default `openLintStore`'s own. */
  readonly connection?: (db: DatabaseSync) => Connection;
}

export function shareLintStore(options: LintStoreShareOptions = {}): LintStoreShare {
  let store: LintStore | null = null;
  const users = new Set<object>();
  const give = (user: object) => {
    if (!users.delete(user) || users.size > 0) return;
    const closing = store;
    store = null;
    closing?.close();
  };
  return {
    take(user, open) {
      if (store === null) {
        const opened = open(options.connection);
        if ("reason" in opened) return opened;
        store = opened;
      }
      users.add(user);
      return { ...store, close: () => give(user) };
    },
    join(user) {
      if (store === null) return null;
      users.add(user);
      return { ...store, close: () => give(user) };
    },
    give,
  };
}
