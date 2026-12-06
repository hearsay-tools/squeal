import { statSync } from "node:fs";
import { join } from "node:path";
import type { RelativePath, RevisionNumber } from "../types/common.js";
import type { SchedulerContext } from "./context.js";
import type { Ledger } from "./ledger.js";

/**
 * Row 011-493 (011 C4 case 2, amended 2026-12-06): the named paths a named
 * wait or a narrow run (`squeal run tests <path>`) sends to the runner as a
 * named `touch`, so a runner whose listing lacks one lists again (`relist`,
 * C14). A path qualifies when it is a file, no listed test file is at it, no
 * closure holds it and it is no environment or declared input (a file some
 * test reads is no test file the listing lacks), and it has no attempt at
 * this revision: at most one listing per path per revision. Whether its
 * globs include it is the runner's to say, so a path they exclude costs one
 * touch and keeps its answer.
 *
 * Review 0.1.767 B1: an attempt is reserved under the lock and ends when its
 * runner part is applied. A request that finds one at this revision, in
 * flight or ended, joins it: it answers after that listing, and asks none.
 */
export class NamedRelist {
  readonly #attempts = new Map<RelativePath, Attempt>();

  /**
   * Under the lock: of `paths`, the ones to send now, each reserved at the
   * ledger's revision, and the end of every attempt this request waits for.
   * `send` hands the runner part of `taken` to the caller, which must start
   * it: every request joined to `taken` waits for it.
   */
  take(context: SchedulerContext, ledger: Ledger, paths: readonly RelativePath[]): NamedAttempt {
    const revision = ledger.revision.number;
    const listed = new Set([...ledger.files.values()].map((file) => file.ref.path));
    const { keys } = context;
    const joined = new Set<Promise<void>>();
    const taken: RelativePath[] = [];
    for (const path of new Set(paths)) {
      const attempt = this.#attempts.get(path);
      if (attempt?.revision === revision) joined.add(attempt.listed);
      else if (
        !listed.has(path) &&
        !keys.isEnvironmentInput(path) &&
        !keys.isDeclaredInput(path) &&
        keys.index.reverse.referencing([path]).length === 0 &&
        isFile(context, path)
      ) {
        taken.push(path);
      }
    }
    let send: (runnerPart: Promise<void>) => void = () => {};
    if (taken.length > 0) {
      const ended = new Promise<void>((resolve) => {
        send = resolve;
      });
      // A request that joins sees a failure; one nobody joins is the caller's alone.
      ended.catch(() => {});
      for (const path of taken) this.#attempts.set(path, { revision, listed: ended });
      joined.add(ended);
    }
    return { taken, send, listed: Promise.all(joined).then(() => {}) };
  }
}

/** One path's attempt: its revision, and the end of its runner part. */
interface Attempt {
  readonly revision: RevisionNumber;
  readonly listed: Promise<void>;
}

/** What one request takes (`NamedRelist.take`). */
export interface NamedAttempt {
  /** The paths this request sends; empty when it only joins. */
  readonly taken: readonly RelativePath[];
  /** Settles the attempt of `taken` as `runnerPart` settles. */
  readonly send: (runnerPart: Promise<void>) => void;
  /** Every attempt this request waits for, this one's included, ended. */
  readonly listed: Promise<void>;
}

function isFile(context: SchedulerContext, path: RelativePath): boolean {
  return statSync(join(context.root, path), { throwIfNoEntry: false })?.isFile() === true;
}
