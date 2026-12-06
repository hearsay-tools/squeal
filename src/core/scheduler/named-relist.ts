import { statSync } from "node:fs";
import { join } from "node:path";
import type { RelativePath, RevisionNumber } from "../types/common.js";
import type { SchedulerContext } from "./context.js";
import type { Ledger } from "./ledger.js";

/**
 * Row 011-493 (011 C4 case 2, amended 2026-12-06): the named paths a named
 * wait or a narrow run (`squeal run tests <path>`) sends to the runner as
 * `touch`, so a runner whose listing lacks one lists again (`relist`, C14).
 * A path qualifies when it is a file, no listed test file is at it, no
 * closure holds it and it is no environment or declared input (a file some
 * test reads is no test file the listing lacks, and a touch of it could
 * cost the runner its instance, task 013-02), and it was
 * not sent at this revision: at most one listing per path per revision.
 * Whether its globs include it is the runner's to say, so a path they
 * exclude costs one touch and keeps its answer.
 */
export class NamedRelist {
  readonly #sent = new Map<RelativePath, RevisionNumber>();

  /** Of `paths`, the ones to send now, marked sent at the ledger's revision. Under the lock. */
  take(context: SchedulerContext, ledger: Ledger, paths: readonly RelativePath[]): RelativePath[] {
    const revision = ledger.revision.number;
    const listed = new Set([...ledger.files.values()].map((file) => file.ref.path));
    const { keys } = context;
    const taken = [...new Set(paths)].filter(
      (path) =>
        this.#sent.get(path) !== revision &&
        !listed.has(path) &&
        !keys.isEnvironmentInput(path) &&
        !keys.isDeclaredInput(path) &&
        keys.index.reverse.referencing([path]).length === 0 &&
        isFile(context, path),
    );
    for (const path of taken) this.#sent.set(path, revision);
    return taken;
  }
}

function isFile(context: SchedulerContext, path: RelativePath): boolean {
  return statSync(join(context.root, path), { throwIfNoEntry: false })?.isFile() === true;
}
