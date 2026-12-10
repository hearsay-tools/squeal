import { failureOf, gitCall, textOf } from "../shared/git.js";
import type { AbsolutePath } from "../types/common.js";

/*
 * Spec 018 D13 as amended 2026-12-10 (row 018-87, review 0.1.784 B1, B2):
 * the first-parent lines `squeal ci publish` places the remote's refs on.
 * A ref may be judged an orphan only when both lines are known in full:
 * the published commit's, and that of the remote's default branch as it is
 * now, so a publisher that runs late never takes the ref of a main commit
 * newer than its own.
 */

/** Local git work: the history walk. */
const LOCAL_TIMEOUT_MS = 30_000;
/** First-parent commits walked; a walk that reaches it is incomplete. */
export const WALK_LIMIT = 100_000;

const TIP = /^([0-9a-f]{40}(?:[0-9a-f]{24})?)\tHEAD$/m;

export interface Line {
  /** `from` and its first-parent ancestors, nearest first. */
  readonly shas: readonly string[];
  /** Why the walk may have left a commit out; absent when it holds the whole line. */
  readonly incomplete?: string;
}

/** `from`'s first-parent line, at most `limit` commits; never throws. */
export async function firstParentLine(
  root: AbsolutePath,
  from: string,
  limit = WALK_LIMIT,
): Promise<Line> {
  const args = ["rev-list", "--first-parent", `--max-count=${limit}`, from];
  const answer = await gitCall(root, args, { timeoutMs: LOCAL_TIMEOUT_MS });
  const text = textOf(answer);
  if (text === null) {
    return {
      shas: [],
      incomplete: `walking ${from}'s history failed: ${failureOf(answer, LOCAL_TIMEOUT_MS)}`,
    };
  }
  const shas = text.split("\n").filter(Boolean);
  return shas.length >= limit
    ? { shas, incomplete: `walking ${from}'s history stopped at ${limit} commits` }
    : { shas };
}

/**
 * The commits on the first-parent line of `remote`'s default branch as the
 * remote lists it now (`git ls-remote --symref <remote> HEAD`), walked in
 * this checkout, which fetches nothing. `{ why }` when that line is not
 * known in full: the listing failed, this checkout does not hold the tip,
 * or the walk is incomplete.
 */
export async function remoteMainLine(
  root: AbsolutePath,
  remote: string,
  network: { readonly timeoutMs: number; readonly env: Readonly<Record<string, string>> },
): Promise<ReadonlySet<string> | { readonly why: string }> {
  const listed = await gitCall(root, ["ls-remote", "--symref", remote, "HEAD"], network);
  const text = textOf(listed);
  if (text === null) {
    return {
      why: `${remote}'s default branch cannot be read: ${failureOf(listed, network.timeoutMs)}`,
    };
  }
  const tip = TIP.exec(text)?.[1];
  if (tip === undefined) return { why: `${remote} names no default branch` };
  const held = await gitCall(root, ["cat-file", "-e", `${tip}^{commit}`], {
    timeoutMs: LOCAL_TIMEOUT_MS,
  });
  if (held.code !== 0) {
    return {
      why: `this checkout does not hold ${tip}, the tip of ${remote}'s default branch, so it cannot tell newer main commits from orphans`,
    };
  }
  const line = await firstParentLine(root, tip);
  return line.incomplete === undefined ? new Set(line.shas) : { why: line.incomplete };
}
