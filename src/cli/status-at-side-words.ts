import { changedText } from "../core/commit/at-keys-walk.js";
import type {
  CommitSideState,
  NotComparable,
  NotDetermined,
  UnlistedWhy,
  Unreached,
} from "../core/commit-side/side.js";
import { leaseWaitUnlisted } from "../core/status/remote-status.js";
import type { WorktreeId } from "../core/types/common.js";
import { COMMIT_DORMANT, OPEN_FAILED, RUN_RETRY } from "./commit-side-listing-words.js";
import { outageText } from "./remote-outage-text.js";
import { type SideState, stateOf } from "./status-at-report.js";

/*
 * Spec 023 (card 3, row 023-96): `status --at`'s words for every commit-side
 * state. Exhaustive over `CommitSideState` and its reason unions, so adding
 * a state or reason does not compile until this file maps it.
 */

export interface StatusWordsContext {
  readonly commit: string;
  readonly own: WorktreeId;
}

/** Map a commit-side state to `status --at`'s `SideState`. */
export function statusWords(state: CommitSideState, context: StatusWordsContext): SideState {
  const at = context.commit.slice(0, 9);
  switch (state.state) {
    case "result": {
      const now = stateOf(state.key, state.records, context.own);
      if ("origin" in now && state.byTree)
        return { ...now, origin: { ...now.origin, kind: "commit" } };
      return now;
    }
    case "to run":
    case "no result":
      return { state: "no result", key: state.key };
    case "pending":
      return { state: "no result", key: state.key, pending: state.phase };
    case "not selected":
      return { state: "no result", key: state.key, notSelected: true, closure: state.closure };
    case "absent":
      return { state: "absent" };
    case "not run":
      switch (state.why.kind) {
        case "setup":
          return {
            state: "not run",
            reason: "setup",
            setup:
              state.why.group === undefined
                ? state.why.text
                : `${state.why.group}: ${state.why.text}`,
          };
        case "budget":
          // not reached by status's adapters
          return { state: "not run", reason: "budget" };
        default:
          return exhaustive(state.why);
      }
    case "not comparable":
      return { state: "not comparable", reason: notComparableText(state.why) };
    case "not determined":
      return notDeterminedState(state.why, at);
    default:
      return exhaustive(state);
  }
}

function notComparableText(why: NotComparable): string {
  switch (why.kind) {
    case "changed":
      return changedText(why.changed);
    case "keyer changed":
      return why.detail;
    case "imports":
      // not reached by status's adapters
      return `imports ${why.path}, absent at ${why.code.slice(0, 9)}`;
    case "needs":
      // not reached by status's adapters
      return `needs ${why.path}`;
    case "daemon refused":
    case "own only":
      return why.text;
    default:
      return exhaustive(why);
  }
}

function notDeterminedState(why: NotDetermined, at: string): SideState {
  switch (why.kind) {
    case "unreached":
      return { state: "not determined", reason: unreachedText(why.why, at) };
    case "ask":
      // not reached by status's adapters
      return { state: "not determined", reason: askText(why.why, why.text, at) };
    case "keyer":
    case "checkout failed":
      return { state: "not determined", reason: `${why.reason}: ${why.detail}` };
    case "listing incomplete":
      return {
        state: "not determined",
        reason: `its commit daemon at ${at}: ${unlistedText(why.why)}`,
      };
    case "no runner lists it":
      return {
        state: "not determined",
        reason:
          why.source === "daemon"
            ? `its commit daemon lists no such test file at ${at}`
            : `no runner lists it at ${at}`,
      };
    case "no longer listed":
      return {
        state: "not determined",
        reason: `its commit daemon lists no such test file at ${at}`,
      };
    case "unkeyed":
      return { state: "not determined", reason: "its commit daemon could not key it" };
    case "closure not stored":
      // not reached by status's adapters
      return {
        state: "not determined",
        reason: "its closure at the commit is not stored for its key",
      };
    case "other key":
      return {
        state: "not determined",
        reason: `the daemon stored it at key ${why.stored.slice(0, 12)}, not at this call's ${why.asked.slice(0, 12)}`,
      };
    case "kept":
      switch (why.why.kind) {
        case "summary":
          return { state: "not determined", reason: `its run kept no result: ${why.why.summary}` };
        case "no result":
          return { state: "no result", key: why.why.key };
        default:
          return exhaustive(why.why);
      }
    default:
      return exhaustive(why);
  }
}

function unreachedText(why: Unreached, at: string): string {
  switch (why.kind) {
    case "none":
      return `no commit daemon serves ${at}`;
    case "budget":
      // not reached by status's adapters
      return `no commit daemon serves ${at}`;
    case "problem":
      return why.text;
    case "read failed":
      return why.detail;
    case "tree read failed":
      // not reached by status's adapters
      return `the commit's tree at ${at}: ${why.detail}`;
    default:
      return exhaustive(why);
  }
}

// not reached by status's adapters
function askText(why: "refused" | "failed" | "not kept", text: string | null, at: string): string {
  switch (why) {
    case "refused":
    case "failed":
      return text ?? "the ask failed";
    case "not kept":
      return text ?? `its commit daemon at ${at} kept no ask`;
    default:
      return exhaustive(why);
  }
}

function unlistedText(why: UnlistedWhy): string {
  switch (why.kind) {
    case "open failed":
      return `${OPEN_FAILED}: ${why.detail}; ${RUN_RETRY}`;
    case "dormant":
      return `${why.pools === null ? COMMIT_DORMANT : leaseWaitUnlisted(why.pools)}; ${RUN_RETRY}`;
    case "outage":
      return `tests not listed: ${outageText(why.outage, "squeal", why.root)}; ${RUN_RETRY}`;
    default:
      return exhaustive(why);
  }
}

function exhaustive(value: never): never {
  throw new Error(`unhandled commit-side state: ${JSON.stringify(value)}`);
}
