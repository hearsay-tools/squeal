import type { Store } from "../../../src/core/types/store.js";
import { at, COMMIT, ROOT, WORKTREE } from "../store/fixture.js";
import { type CaseHow, type CaseStores, withStores } from "./fixture.js";
import { type GoldenCase, plain } from "./case.js";

/* Row 032-14: helpers the cases of `sections.jsonl` share. */

/** The worktree's row with a live-looking daemon record, and `revisions` revisions. */
export function registered(store: Store, revisions = 1): void {
  store.worktrees.upsert({
    id: WORKTREE,
    root: ROOT,
    commonDir: `${ROOT}/.git`,
    isMain: true,
    registeredAt: at(0),
    daemon: {
      socketPath: `${ROOT}/.git/squeal/daemon.sock`,
      startedAt: at(0),
      heartbeatAt: at(1),
      heartbeatIntervalMs: 5_000,
      squealVersion: "0.0.0-contract",
      token: "token-0001",
    },
  });
  for (let n = 1; n <= revisions; n++) {
    store.revisions.append({
      worktreeId: WORKTREE,
      createdAt: at(1 + n),
      head: COMMIT,
      dirty: false,
      trigger: "watch",
      changes: [{ path: "src/a.ts", oldHash: null, newHash: `h${n}` }],
    });
  }
}

/**
 * One golden case: the stores `build` writes, then `read`'s inputs and
 * output; the stores' dump leads the input.
 */
export async function goldenCase(
  kind: string,
  name: string,
  how: CaseHow,
  build: (s: CaseStores) => void | Promise<void>,
  read: (s: CaseStores) => { readonly input?: Record<string, unknown>; readonly output: unknown },
): Promise<GoldenCase> {
  const { stores, value } = await withStores(how, build, read);
  return {
    kind,
    name,
    input: { stores, worktreeId: WORKTREE, ...plainObject(value.input ?? {}) },
    output: plain(value.output),
  };
}

function plainObject(value: Record<string, unknown>): Record<string, unknown> {
  return plain(value) as Record<string, unknown>;
}
