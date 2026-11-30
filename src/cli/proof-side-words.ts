import { changedText } from "../core/commit/at-keys-walk.js";
import type {
  CommitSideState,
  NotComparable,
  NotDetermined,
  UnlistedWhy,
  Unreached,
} from "../core/commit-side/side.js";
import { NOT_RUN_BUDGET } from "../core/proof/verdict.js";
import type { RelativePath } from "../core/types/common.js";
import { endOfRecords } from "./proof-run.js";
import type { SideFile } from "./proof-side.js";
import { sideOutageText } from "./remote-outage-text.js";
import { COMMIT_DORMANT, OPEN_FAILED, PROOF_RETRY } from "./status-at-unlisted.js";

/*
 * Spec 023 (card 3, row 023-96): `squeal proof`'s words for every commit-side
 * state. Exhaustive over `CommitSideState` and its reason unions, so adding
 * a state or reason does not compile until this file maps it.
 */

export interface ProofWordsContext {
  readonly commit: string;
  readonly path: RelativePath;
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
    case "not selected":
      return unknown("not run (not needed)");
    case "pending":
      return unknown(NOT_RUN_BUDGET);
    case "absent":
      return unknown(`${context.path} does not exist at ${at}`);
    case "not run":
      switch (state.why.kind) {
        case "setup":
          return unknown(
            state.why.group === undefined
              ? `the commit daemon's setup at ${at} failed: ${state.why.text}`
              : `${state.why.group}: ${state.why.text}`,
          );
        case "budget":
          return unknown(NOT_RUN_BUDGET);
        default:
          return exhaustive(state.why);
      }
    case "not comparable":
      return unknown(notComparableText(state.why));
    case "not determined":
      return unknown(notDeterminedText(state.why, at));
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

function notDeterminedText(why: NotDetermined, at: string): string {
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
      return sideOutageText(`no runner lists it at ${at}`);
    case "no longer listed":
      return "its commit daemon no longer lists it";
    case "unkeyed":
      return why.at === "open"
        ? "its commit daemon could not key it (a runner call failed there)"
        : "its commit daemon could not key it";
    case "closure not stored":
      return "its closure at the commit is not stored for its key";
    case "kept":
      switch (why.why.kind) {
        case "summary":
        case "no result":
          return "its commit daemon kept no result for it";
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
    case "problem":
      return why.text;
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
      return `${why.pools === null ? COMMIT_DORMANT : why.pools.join(", ")}; ${PROOF_RETRY}`;
    case "outage":
      return `tests not listed: ${why.detail}; ${PROOF_RETRY}`;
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
