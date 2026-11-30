import type { ProjectName, RelativePath } from "../types/common.js";
import type { TestFileRef } from "../types/keys.js";
import type { NotRunReason } from "../types/not-run.js";
import { NOTHING_CHANGED } from "./context.js";
import { clearBlocked, clearUnknown, type FileState } from "./files.js";
import type { Ledger, SettleOptions } from "./ledger.js";
import type { RecordedCause } from "./unknown-files.js";

/** One failed runner call: its message and, when it was a `NotRunError`, its reason value (row 026-73). */
export interface RecordedFailure {
  readonly reason: string;
  readonly notRun: NotRunReason | null;
}

/**
 * Failed runner calls of one revision, by project; `null` is every project.
 * Spec 001 D5: "when environment, invalidation or closure resolution fails
 * for a project, every test file of that project becomes `unknown`".
 */
export type Failures = Map<ProjectName | null, RecordedFailure>;

/** Records a failure; the first one of a project gives the reason. */
export function failed(
  failures: Failures,
  project: ProjectName | null,
  reason: string,
  notRun: NotRunReason | null = null,
): void {
  if (!failures.has(project)) failures.set(project, { reason, notRun });
}

/**
 * Blocks the files of failed projects; with no failure, settles the files a
 * previous one blocked, as the revision's own settle did (`options`: its
 * direct importers and whether it is catch-up, review wave 5, B2).
 */
export function settleFailures(
  ledger: Ledger,
  failures: Failures,
  retrying: boolean,
  changed: ReadonlySet<RelativePath>,
  options: SettleOptions = {},
): void {
  if (failures.size > 0) block(ledger, failures);
  else if (retrying) ledger.settle(unblock(ledger), changed, options);
}

/**
 * Spec 001 D5: "when environment, invalidation or closure resolution fails
 * for a project, every test file of that project becomes `unknown` at this
 * revision with the runner's message as the reason". A blocked file is not
 * queued until `unblock`; the next revision or `run --all` retries the runner
 * (`Ledger.broken`). `only` narrows the files blocked (task 001-382: those
 * a run that failed to start kept from running, whose `cause` is `setup`).
 * Returns the files blocked.
 */
export function block(
  ledger: Ledger,
  failures: Failures,
  only: (file: FileState) => boolean = () => true,
  cause: RecordedCause = "runner",
): FileState[] {
  const every = failures.get(null);
  // By the sentence, as before the value: files of two projects with one reason are one mark.
  const byReason = new Map<string, { failure: RecordedFailure; files: FileState[] }>();
  for (const file of ledger.files.values()) {
    const failure = every ?? failures.get(file.ref.project);
    if (failure === undefined || file.blocked !== null || !only(file)) continue;
    file.blocked = failure.reason;
    file.blockedNotRun = failure.notRun;
    if (!ledger.queue.isForced(file.ref)) ledger.queue.remove(file.ref);
    const marked = byReason.get(failure.reason);
    if (marked) marked.files.push(file);
    else byReason.set(failure.reason, { failure, files: [file] });
  }
  for (const { failure, files } of byReason.values()) {
    ledger.markUnknown(
      files.map((file) => ({ file, key: file.key })),
      failure.reason,
      { cause, notRun: failure.notRun },
    );
  }
  ledger.broken = true;
  return [...byReason.values()].flatMap((marked) => marked.files);
}

/** The runner works again: every blocked file is settled anew. Returns them. */
function unblock(ledger: Ledger): TestFileRef[] {
  const refs: TestFileRef[] = [];
  for (const file of ledger.files.values()) {
    if (file.blocked === null) continue;
    clearBlocked(file);
    clearUnknown(file);
    // Its known states are re-derived from the results under its key.
    ledger.touch(file);
    refs.push(file.ref);
  }
  ledger.broken = false;
  return refs;
}

/**
 * Row 026-58 (#333): a runner retry made for `only`'s blocked files, such
 * as those a lost remote blocked, once it is back (`outage-recovery.ts`).
 * Each of them unblocks and is settled anew unless a failure of this retry
 * applies to its project; then it stays blocked with that newer reason.
 * Files blocked for another reason stay as they are; a file this retry's
 * failure reaches is blocked as `block` does.
 */
export function settleRecovered(
  ledger: Ledger,
  failures: Failures,
  only: (file: FileState) => boolean,
): void {
  const every = failures.get(null);
  const freed: TestFileRef[] = [];
  for (const file of ledger.files.values()) {
    if (file.blocked === null || !only(file)) continue;
    // Unblocked here, so `block` marks it again with this retry's reason.
    clearBlocked(file);
    if ((every ?? failures.get(file.ref.project)) !== undefined) continue;
    clearUnknown(file);
    ledger.touch(file);
    freed.push(file.ref);
  }
  if (failures.size > 0) block(ledger, failures);
  ledger.broken = [...ledger.files.values()].some((file) => file.blocked !== null);
  if (freed.length > 0) ledger.settle(freed, NOTHING_CHANGED);
}
