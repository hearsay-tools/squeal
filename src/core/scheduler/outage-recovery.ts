import { markOutageTried, readRetries } from "../retry/records.js";
import type { TestFileRef } from "../types/keys.js";
import type { NotRunReason } from "../types/not-run.js";
import type { Store } from "../types/store.js";
import { NOTHING_CHANGED } from "./context.js";
import { clearUnknown, type FileState } from "./files.js";
import type { Ledger } from "./ledger.js";
import type { Request } from "./request-intake-types.js";
import { takeRetries } from "./retries.js";
import { fetchRunnerRetry, keyRunnerRetry, storeRunnerRetry } from "./revision.js";
import { runnerPartBound } from "./runner-work-bound.js";
import { storedOutages } from "./stored-outages.js";

/*
 * Row 026-58 (#333; spec 026 D8.3, D14; 021 D13): a remote that plans
 * (`planning: "remote"`) and is lost under `whenLost: "not-run"` rejects
 * the runner's planning calls, so every file is blocked with the remote's
 * outage as its reason (spec 001 D5), and a request a `squeal retry` or a
 * named wait stored for one of them is never claimed: a blocked file is not
 * queued. Only a new revision or `run --all` asked the runner again.
 *
 * Once the remote is back (`Scheduler.requeueUnknown` on the lane's
 * recovery), or when a request is asked for a file it blocked
 * (`Scheduler.requestRetries`), the runner is asked again once, for the
 * blocked files whose not-run reason `match`es only: they unblock and are
 * settled, so the stored request is claimed and runs. A retry that fails
 * again leaves them blocked with its newer reason, and asks nothing more
 * until the next recovery or request; a file blocked for another reason
 * stays blocked. Then the `unknown` files whose not-run reason matches are
 * queued again (row 026-32, row 026-73) and the pending requests are taken.
 * Row 026-108 S2 (#352): so are the files a predecessor daemon's outage left
 * `unknown`, which this daemon knows from the store alone (`storedOutages`).
 *
 * Row 026-108 S4 (#341, #352): the runner is asked outside the scheduler's
 * lock (`unlocked`), so status reads and edits go on while the remote is
 * slow to answer, and one bound holds for all its calls together
 * (`runnerPartBound`, `whole`). A retry abandoned at that bound stores
 * nothing: its blocked files keep their outage reason, so the next recovery
 * or request asks again, and the abandoned call is a note. Row 026-108 R1
 * (review 0.1.761, B1): an edit reconciled meanwhile keeps the walks read
 * from the files it changed off the keys it set (`storeRunnerRetry`); the
 * edit's refinement reads those test files again.
 */

/** Whether `ledger` holds a file blocked for a not-run reason `match` accepts. */
function blockedFor(ledger: Ledger, match: (reason: NotRunReason) => boolean): boolean {
  for (const file of ledger.files.values()) {
    if (file.blocked !== null && file.blockedNotRun !== null && match(file.blockedNotRun))
      return true;
  }
  return false;
}

/**
 * Whether a pending `squeal retry` or named-wait request waits on a file
 * `match`'s outage blocked at its key: one runner retry may free it.
 */
export function blockedRequest(
  store: Store,
  ledger: Ledger,
  match: (reason: NotRunReason) => boolean,
): boolean {
  if (!blockedFor(ledger, match)) return false;
  return readRetries(store).some((r) => {
    if (r.end !== null) return false;
    const file = ledger.file(r.testFile);
    return (
      file?.blocked != null &&
      file.blockedNotRun !== null &&
      file.key === r.key &&
      match(file.blockedNotRun)
    );
  });
}

/**
 * The recovery as the request intake takes it: the runner asked again for
 * the files `match`'s outage blocked, then the matching `unknown` files
 * queued again and the pending requests taken. Answers how many files it
 * queued again (`claimed` hears those the requests queue).
 */
export function outageRecoveryRequest(
  match: (reason: NotRunReason) => boolean,
  claimed: (file: FileState) => void,
): Request<number> {
  const only = (file: FileState) =>
    file.blocked !== null && file.blockedNotRun !== null && match(file.blockedNotRun);
  // Whether this recovery asked the runner: the requests still blocked after it are stamped.
  let attempted = false;
  return {
    operation: "taking a remote's recovery",
    runnerWake: { skip: "D14.5: outage recovery wakes no deferred or dormant runner" },
    start: { closed: 0 },
    installWait: { atOnce: 0 },
    runnerWork: {
      unlocked: true,
      whenPending: async (context, ledger) => {
        if (!blockedFor(ledger, match)) return null;
        const bound = runnerPartBound(context, { whole: true });
        const retry = await fetchRunnerRetry(context, ledger, only, bound).finally(() =>
          bound.end(),
        );
        if (retry === null) return null;
        attempted = true;
        // Row 026-108 S4: no answer in time says nothing new: the files keep their outage.
        if (bound.abandoned) return null;
        let touched: TestFileRef[] = [];
        return {
          key: async () => {
            touched = await keyRunnerRetry(context, retry);
          },
          store: (held, meanwhile) =>
            storeRunnerRetry(context, held, retry, touched, only, meanwhile),
        };
      },
    },
    store: {
      stage: (context, ledger) => {
        const stored = storedOutages(context.store, context.worktreeId, ledger, match);
        const requeued = requeueMatching(ledger, match, stored);
        const covered: FileState[] = [...requeued];
        takeRetries(context, ledger, (file) => {
          covered.push(file);
          claimed(file);
        });
        ledger.commit();
        if (attempted)
          markOutageTried(context.store, stillHeld(context.store, ledger, only), context.now());
        return { answer: requeued.length, covered };
      },
      record: { skip: "its answer carries no id: no wait reads its covered files" },
    },
    wake: {
      coveredLanes: "a file it queued again joins its lane's next tier, as a retry's does",
    },
  };
}

/**
 * Row 026-32, row 026-73: the `unknown` files whose not-run reason
 * `match`es, at the key they were marked at, settled again. The ledger's
 * own reasons, never the stored 256-file sample (review 0.1.637 B2); a
 * blocked, queued or running file stays. Row 026-108 S2: with `stored`, a
 * predecessor's (`storedOutages`), settled again with them.
 */
function requeueMatching(
  ledger: Ledger,
  match: (reason: NotRunReason) => boolean,
  stored: readonly FileState[],
): FileState[] {
  const files: FileState[] = [];
  for (const file of stored) {
    ledger.touch(file);
    files.push(file);
  }
  for (const file of ledger.files.values()) {
    if (file.key === null || file.unknownKey !== file.key || file.unknownNotRun === null) continue;
    if (file.blocked !== null || file.phase !== null) continue;
    if (!match(file.unknownNotRun)) continue;
    clearUnknown(file);
    ledger.touch(file);
    files.push(file);
  }
  if (files.length > 0)
    ledger.settle(
      files.map((f) => f.ref),
      NOTHING_CHANGED,
    );
  return files;
}

/** The pending requests whose file is still blocked at their key for a reason `only` accepts. */
function stillHeld(store: Store, ledger: Ledger, only: (file: FileState) => boolean): Set<string> {
  const ids = new Set<string>();
  for (const r of readRetries(store)) {
    if (r.end !== null) continue;
    const file = ledger.file(r.testFile);
    if (file !== undefined && file.key === r.key && only(file)) ids.add(r.id);
  }
  return ids;
}
