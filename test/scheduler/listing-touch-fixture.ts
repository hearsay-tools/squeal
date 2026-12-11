import { createFsHasher } from "../../src/core/hash/hasher.js";
import { statCandidates } from "../../src/core/revision/reconcile.js";
import { connectionOf } from "../../src/core/store/store.js";
import type { RelativePath } from "../../src/core/types/common.js";
import type { Policy } from "../../src/core/types/policy.js";
import {
  type CatchUpFile,
  type CatchUpRepo,
  type CatchUpSide,
  catchUpSide,
} from "./catch-up-fixture.js";

/*
 * Row 025-58: one daemon start of `listing-touch.test.ts` and
 * `listing-components.test.ts`, lookup-only unless `policy` says otherwise;
 * each walk gives its file's list from `lists`. Real store, keying and
 * scheduler.
 */

export const LOOKUP_ONLY: Partial<Policy> = { baseline: { onStart: "lookup-only" } };

export interface Started {
  readonly walked: string[];
  readonly current: (path: string) => boolean;
  readonly key: (path: string) => string | undefined;
  /** The SQL the start's store connection ran, its reads and writes. */
  readonly sql: string[];
}

export interface StartOptions {
  /** The test files, and the list each one's walk gives (its own path where none is named). */
  readonly files: readonly CatchUpFile[];
  readonly lists: Readonly<Record<string, readonly string[]>>;
  readonly policy?: Partial<Policy>;
  /** Runs on the live daemon before it closes. */
  readonly live?: (
    side: CatchUpSide,
    batch: (...paths: string[]) => Promise<void>,
  ) => Promise<void>;
  /** The first walk of this test file throws. */
  readonly throwOn?: string;
}

export async function startListing(
  repo: CatchUpRepo,
  root: string,
  opts: StartOptions,
): Promise<Started> {
  const walked: string[] = [];
  let throwOn = opts.throwOn;
  const side = catchUpSide(repo, root, {
    files: opts.files,
    hostSlots: 1,
    policy: opts.policy ?? LOOKUP_ONLY,
    wrapRunner: (runner) => {
      runner.closure = async (testFile) => {
        walked.push(testFile.path);
        if (throwOn === testFile.path) {
          throwOn = undefined;
          throw new Error("listing-touch: the closure fails once");
        }
        return { testFile, paths: [...(opts.lists[testFile.path] ?? [testFile.path])] };
      };
      return runner;
    },
  });
  const sql: string[] = [];
  const conn = connectionOf(side.store);
  for (const method of ["run", "get", "all"] as const) {
    const original = conn[method].bind(conn) as (sql: string, ...p: unknown[]) => unknown;
    Object.assign(conn, {
      [method]: (text: string, ...params: unknown[]) => {
        sql.push(text);
        return original(text, ...params);
      },
    });
  }
  const hasher = createFsHasher(root, "sha1");
  const batch = async (...paths: string[]) => {
    const candidates = await statCandidates(paths as RelativePath[], hasher);
    await side.scheduler.handleBatch({ trigger: "watch", paths: candidates });
    await side.quiet();
  };
  await side.scheduler.start();
  await side.quiet();
  await opts.live?.(side, batch);
  const keys = side.store.testFileKeys.list(side.worktreeId);
  const answer = {
    walked: [...walked].sort(),
    current: (path: string) => side.current(path),
    key: (path: string) => keys.find((k) => k.testFile.path === path)?.key ?? undefined,
    sql,
  };
  await side.scheduler.close();
  side.stopBeat();
  return answer;
}
