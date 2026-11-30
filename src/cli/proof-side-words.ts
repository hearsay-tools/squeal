import { changedText } from "../core/commit/at-keys-walk.js";
import type {
  CommitSideState,
  NotComparable,
  NotDetermined,
  UnlistedWhy,
  Unreached,
} from "../core/commit-side/side.js";
import { NOT_RUN_BUDGET } from "../core/proof/verdict.js";
import { leaseWaitUnlisted } from "../core/status/remote-status.js";
import type { AbsolutePath } from "../core/types/common.js";
import { endOfRecords } from "./proof-run.js";
import type { SideFile } from "./proof-side.js";
import {
  outageProofText,
  outageText,
  type RemoteOutage,
  sideOutageText,
} from "./remote-outage-text.js";
import { COMMIT_DORMANT, OPEN_FAILED, PROOF_RETRY } from "./status-at-unlisted.js";

/*
 * Spec 023 (card 3, row 023-96): `squeal proof`'s words for every commit-side
 * state. Exhaustive over `CommitSideState` and its reason unions, so adding
 * a state or reason does not compile until this file maps it.
 */

export interface ProofWordsContext {
  readonly commit: string;
  /** Row 026-31 (`blockedTexts`): recorded remote outage explaining this file on a daemon. */
  readonly outage?: RemoteOutage | null;
  /** Review 0.1.676 B3: the commit daemon's worktree root, named in `remote sleep`. */
  readonly treeRoot?: AbsolutePath;
}

/** Map a commit-side state to `squeal proof`'s `SideFile`. */
export function proofWords(state: CommitSideState, context: ProofWordsContext): SideFile {
  const at = context.commit.slice(0, 9);
  switch (state.state) {
    case "result":
      return {
        end: endOfRecords(state.records),
        from: state.ranHere ? "run" : "store",
        stored: true,
        notStored: null,
        runs: state.ranHere ? 1 : 0,
      };
    case "to run":
    case "no result":
      return unknown("not run (not needed)");
    case "not selected":
      // not reached by proof's adapters
      return unknown("not run (not needed)");
    case "pending":
      return unknown(NOT_RUN_BUDGET);
    case "absent":
      return unknown(
        state.detail !== null
          ? sideOutageText(state.detail)
          : // not reached by proof's adapters
            `does not exist at ${at}`,
      );
    case "not run":
      switch (state.why.kind) {
        case "setup":
          return unknown(
            state.why.group === undefined
              ? `the commit daemon's setup at ${at} failed: ${state.why.text}`
              : // not reached by proof's adapters
                `${state.why.group}: ${state.why.text}`,
          );
        case "budget":
          return unknown(NOT_RUN_BUDGET);
        default:
          return exhaustive(state.why);
      }
    case "not comparable":
      return unknown(notComparableText(state.why));
    case "not determined":
      return unknown(notDeterminedText(state.why, at, context));
    default:
      return exhaustive(state);
  }
}

function notComparableText(why: NotComparable): string {
  switch (why.kind) {
    case "changed":
      return why.condition
        ? `${changedText(why.changed)}; the condition is not known to hold`
        : changedText(why.changed);
    case "keyer changed":
      return sideOutageText(why.detail);
    case "imports":
      return `imports ${why.path}, absent at ${why.code.slice(0, 9)}`;
    case "needs":
      return `needs ${why.path}`;
    case "daemon refused":
    case "own only":
      return why.text;
    default:
      return exhaustive(why);
  }
}

function notDeterminedText(why: NotDetermined, at: string, context: ProofWordsContext): string {
  switch (why.kind) {
    case "unreached":
      return unreachedText(why.why, at);
    case "ask":
      return askText(why.why, why.text, at);
    case "keyer":
    case "checkout failed":
      return sideOutageText(why.detail);
    case "listing incomplete":
      return `its commit daemon at ${at}: ${unlistedText(why.why)}`;
    case "no runner lists it":
      return why.source === "daemon"
        ? withBlockedOutage(`no runner lists it at ${at}`, context)
        : sideOutageText(`no runner lists it at ${at}`);
    case "no longer listed":
      return "its commit daemon no longer lists it";
    case "unkeyed":
      return why.at === "open"
        ? withBlockedOutage(
            "its commit daemon could not key it (a runner call failed there)",
            context,
          )
        : "its commit daemon could not key it";
    case "closure not stored":
      return withBlockedOutage("its closure at the commit is not stored for its key", context);
    case "other key":
      // not reached by proof's adapters
      return `the daemon stored it at key ${why.stored.slice(0, 12)}, not at this call's ${why.asked.slice(0, 12)}`;
    case "kept":
      switch (why.why.kind) {
        case "summary":
          // not reached by proof's adapters
          return "its commit daemon kept no result for it";
        case "no result":
          return "its commit daemon kept no result for it";
        default:
          return exhaustive(why.why);
      }
    default:
      return exhaustive(why);
  }
}

function withBlockedOutage(base: string, context: ProofWordsContext): string {
  if (context.outage == null) return base;
  return `${base}: ${outageProofText(context.outage, context.treeRoot)}`;
}

function unreachedText(why: Unreached, at: string): string {
  switch (why.kind) {
    case "none":
      // not reached by proof's adapters
      return `no commit daemon serves ${at}`;
    case "problem":
      return why.late === true ? NOT_RUN_BUDGET : why.text;
    case "read failed":
      return `its commit daemon at ${at}: ${why.detail}`;
    case "tree read failed":
      return `the commit's tree at ${at}: ${why.detail}`;
    case "budget":
      return NOT_RUN_BUDGET;
    default:
      return exhaustive(why);
  }
}

function askText(why: "refused" | "failed" | "not kept", text: string | null, at: string): string {
  switch (why) {
    case "refused":
      return `its commit daemon at ${at} took no run: ${text ?? ""}`;
    case "not kept":
      return text ?? `its commit daemon at ${at} kept no ask`;
    case "failed":
      return text ?? "the commit daemon's ask failed";
    default:
      return exhaustive(why);
  }
}

function unlistedText(why: UnlistedWhy): string {
  switch (why.kind) {
    case "open failed":
      return `${OPEN_FAILED}: ${why.detail}; ${PROOF_RETRY}`;
    case "dormant":
      return `${why.pools === null ? COMMIT_DORMANT : leaseWaitUnlisted(why.pools)}; ${PROOF_RETRY}`;
    case "outage":
      return `tests not listed: ${outageText(why.outage, "squeal", why.root)}; ${PROOF_RETRY}`;
    default:
      return exhaustive(why);
  }
}

function unknown(reason: string): SideFile {
  return { end: { end: "unknown", reason }, from: null, stored: false, notStored: null, runs: 0 };
}

function exhaustive(value: never): never {
  throw new Error(`unhandled commit-side state: ${JSON.stringify(value)}`);
}
