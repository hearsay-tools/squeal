import { failureOf, gitCall, networkEnv, textOf } from "../shared/git.js";
import { EXPORT_NAME, refOf, remoteExports } from "../shared/refs.js";
import { sourceLabel } from "../store/imports.js";
import { decodeBundle } from "../store/transfer-bundle.js";
import type { AbsolutePath, EpochMs } from "../types/common.js";
import { firstParentLine, remoteMainLine } from "./placement.js";
import { resultDates } from "./result-dates.js";
import { isCarryExport } from "./select-types.js";

/*
 * Spec 018 D13: `squeal ci publish`. One ref per main commit,
 * `<prefix>/<sha>`, so writers never conflict; it points at a parentless
 * commit whose tree holds the export as it is (`transport.md` 1). The same
 * push deletes the refs of main commits beyond the newest `keep`
 * (`transport.md` 2), and, as amended 2026-12-10 (row 018-87), the refs of
 * commits off the published commit's first-parent line whose results commit
 * is older than `ORPHAN_AGE_MS`: merge groups that never landed. A pull
 * request run publishes nothing.
 */

/** Local git work: objects and the history walk. */
const LOCAL_TIMEOUT_MS = 30_000;
/** A push of about 2 MB, or a listing, from a CI runner. */
export const PUBLISH_NETWORK_TIMEOUT_MS = 120_000;
/**
 * A ref off the first-parent line older than this is an orphan: no merge
 * queue keeps a group this long, so the ref of a group still in flight, or
 * of a main commit newer than this checkout, is younger.
 */
export const ORPHAN_AGE_MS = 24 * 3_600_000;
/** `GITHUB_EVENT_NAME`s of pull request runs, whose code must never write a ref readers trust. */
const PULL_REQUEST_EVENTS: ReadonlySet<string> = new Set(["pull_request", "pull_request_target"]);

/** Squeal's own identity on the results commit, which holds no project file. */
const IDENTITY = { name: "Squeal", email: "squeal@invalid" };

export interface PublishInput {
  /** A checkout that holds the export's commit and its first-parent history. */
  readonly root: AbsolutePath;
  /** The export file (`squeal ci export`). */
  readonly bytes: Buffer;
  /** Main commits whose refs stay, the export's own included; at least 1. */
  readonly keep: number;
  readonly remote: string;
  /** `shared.ref`, for example `refs/squeal`. */
  readonly prefix: string;
  readonly networkTimeoutMs?: number;
  /** The CI event (`GITHUB_EVENT_NAME`); a pull request's is refused. */
  readonly event?: string;
  /** The clock orphan refs are aged by; without one, no orphan is deleted. */
  readonly now?: EpochMs;
}

export interface Published {
  readonly ref: string;
  /** The results commit the ref points at. */
  readonly result: string;
  /** Main commits whose refs this push deleted, newest first. */
  readonly deleted: readonly string[];
  /** Commits off the first-parent line whose refs this push deleted as older than `ORPHAN_AGE_MS`. */
  readonly orphans: readonly string[];
  /** Commits whose refs the remote refused to delete, main commits' and orphans'. */
  readonly failed: readonly string[];
  /**
   * Refs kept off this commit's first-parent line: not on the remote's
   * default branch line either, and young, undated or not judged.
   */
  readonly unplaced: number;
  /** This checkout is shallow, so older refs may be among `unplaced`. */
  readonly shallow: boolean;
  /** Why no ref off the line was judged an orphan this run, as a clause. */
  readonly unjudged?: string;
}

export type PublishOutcome = Published | { readonly refused: string };

/** Why a run of `event` may not publish, or `null` when it may. */
export function eventRefusal(event: string | undefined): string | null {
  return event !== undefined && PULL_REQUEST_EVENTS.has(event)
    ? `a ${event} run never publishes (GITHUB_EVENT_NAME=${event}): code a pull request brings must not write results refs`
    : null;
}

/** Publishes `input.bytes` for its header's commit; never throws. */
export async function publishExport(input: PublishInput): Promise<PublishOutcome> {
  const { root, prefix, remote } = input;
  const pullRequest = eventRefusal(input.event);
  if (pullRequest !== null) return { refused: pullRequest };
  const bundle = decodeBundle(input.bytes);
  if (typeof bundle === "string") return { refused: bundle };
  // D40 item 2: a pull request's carry export never reaches a results ref.
  if (isCarryExport(bundle)) {
    return { refused: "the export is a carry export (ci export --carry or --select)" };
  }
  const commit = bundle.header.commit;
  if (commit === null) return { refused: "the export names no commit (an unborn HEAD)" };
  const local = (args: readonly string[], input?: Buffer | string) =>
    gitCall(root, args, { timeoutMs: LOCAL_TIMEOUT_MS, ...(input === undefined ? {} : { input }) });
  if ((await local(["cat-file", "-e", `${commit}^{commit}`])).code !== 0) {
    return {
      refused: `this checkout does not hold commit ${commit}; publish from a checkout of it`,
    };
  }
  const result = await resultCommit(root, input.bytes, commit, bundle.header);
  if (typeof result !== "string") return result;

  const timeoutMs = input.networkTimeoutMs ?? PUBLISH_NETWORK_TIMEOUT_MS;
  const env = await networkEnv(root);
  const existing = await remoteExports(root, remote, prefix, { timeoutMs, env });
  if ("timedOut" in existing) {
    return { refused: `cannot list ${remote}'s results refs: ${failureOf(existing, timeoutMs)}` };
  }
  const line = await firstParentLine(root, commit);
  const position = new Map(line.shas.map((sha, i) => [sha, i] as const));
  const deleted: string[] = [];
  const off = new Map<string, string>();
  for (const [sha, target] of existing) {
    const at = position.get(sha);
    if (at === undefined) off.set(sha, target);
    else if (at >= input.keep) deleted.push(sha);
  }
  deleted.sort((a, b) => (position.get(a) ?? 0) - (position.get(b) ?? 0));
  const shallow = textOf(await local(["rev-parse", "--is-shallow-repository"])) === "true";
  const checkout = { shallow, incomplete: line.incomplete };
  const aged = await orphansOf(input, off, checkout, { timeoutMs, env });

  const ref = refOf(prefix, commit);
  const push = await gitCall(
    root,
    [
      "push",
      "--porcelain",
      "--no-verify",
      // An orphan goes only if its ref still names the results commit that was dated.
      ...aged.orphans.map((sha) => `--force-with-lease=${refOf(prefix, sha)}:${off.get(sha)}`),
      remote,
      `+${result}:${ref}`,
      ...[...deleted, ...aged.orphans].map((sha) => `:${refOf(prefix, sha)}`),
    ],
    { timeoutMs, env },
  );
  const updates = porcelain(push.stdout.toString("utf8"));
  if (!updates.get(ref)) return { refused: `cannot push ${ref}: ${failureOf(push, timeoutMs)}` };
  const took = (sha: string) => updates.get(refOf(prefix, sha)) === true;
  return {
    ref,
    result,
    deleted: deleted.filter(took),
    orphans: aged.orphans.filter(took),
    failed: [...deleted, ...aged.orphans].filter((sha) => !took(sha)),
    unplaced: off.size - aged.orphans.length - aged.onMain,
    shallow,
    ...(aged.unjudged === undefined ? {} : { unjudged: aged.unjudged }),
  };
}

/**
 * The refs in `off` (off the published commit's first-parent line) to
 * delete: those also off the remote's default branch line, whose results
 * commit is older than `ORPHAN_AGE_MS`. None from a shallow checkout, which
 * cannot place older main commits, none without a clock, and none when
 * either line is not known in full (review 0.1.784 B1, B2); a ref whose age
 * cannot be read stays. `onMain` counts the refs of main commits newer than
 * the published one.
 */
async function orphansOf(
  input: PublishInput,
  off: ReadonlyMap<string, string>,
  checkout: { readonly shallow: boolean; readonly incomplete: string | undefined },
  network: { readonly timeoutMs: number; readonly env: Readonly<Record<string, string>> },
): Promise<{ readonly orphans: string[]; readonly onMain: number; readonly unjudged?: string }> {
  const { now } = input;
  if (checkout.shallow || now === undefined || off.size === 0) return { orphans: [], onMain: 0 };
  if (checkout.incomplete !== undefined) {
    return { orphans: [], onMain: 0, unjudged: checkout.incomplete };
  }
  const main = await remoteMainLine(input.root, input.remote, network);
  if ("why" in main) return { orphans: [], onMain: 0, unjudged: main.why };
  const candidates = new Map([...off].filter(([sha]) => !main.has(sha)));
  const onMain = off.size - candidates.size;
  if (candidates.size === 0) return { orphans: [], onMain };
  const dates = await resultDates({ ...input, refs: candidates, ...network });
  if ("unread" in dates) {
    return { orphans: [], onMain, unjudged: `their age cannot be read: ${dates.unread}` };
  }
  const orphans = [...candidates.keys()].filter((sha) => {
    const date = dates.get(sha);
    return date !== undefined && now - date > ORPHAN_AGE_MS;
  });
  return { orphans: orphans.sort(), onMain };
}

/**
 * The results commit: the export as one blob in a tree, no parent, Squeal's
 * identity, and the export's creation time, so the same export makes the
 * same commit.
 */
async function resultCommit(
  root: AbsolutePath,
  bytes: Buffer,
  commit: string,
  header: Parameters<typeof sourceLabel>[0],
): Promise<string | { readonly refused: string }> {
  const call = (args: readonly string[], input: Buffer | string, env = {}) =>
    gitCall(root, args, { timeoutMs: LOCAL_TIMEOUT_MS, input, env });
  const blob = await call(["hash-object", "-w", "--stdin"], bytes);
  const blobId = textOf(blob);
  if (blobId === null) return { refused: `cannot store the export: ${failureOf(blob, 0)}` };
  const tree = await call(["mktree"], `100644 blob ${blobId}\t${EXPORT_NAME}\n`);
  const treeId = textOf(tree);
  if (treeId === null) return { refused: `cannot store the export: ${failureOf(tree, 0)}` };
  const date = `${Math.floor(header.createdAt / 1000)} +0000`;
  const made = await call(
    ["commit-tree", "--no-gpg-sign", treeId],
    `Squeal results for ${commit}\n\n${sourceLabel(header)}\n`,
    {
      GIT_AUTHOR_NAME: IDENTITY.name,
      GIT_AUTHOR_EMAIL: IDENTITY.email,
      GIT_AUTHOR_DATE: date,
      GIT_COMMITTER_NAME: IDENTITY.name,
      GIT_COMMITTER_EMAIL: IDENTITY.email,
      GIT_COMMITTER_DATE: date,
    },
  );
  const madeId = textOf(made);
  return madeId === null ? { refused: `cannot store the export: ${failureOf(made, 0)}` } : madeId;
}

/**
 * `git push --porcelain`'s lines, by remote ref: whether its update took.
 * A line is `<flag> TAB <from>:<to> TAB <summary>`; `!` is a rejection.
 */
function porcelain(stdout: string): Map<string, boolean> {
  const updates = new Map<string, boolean>();
  for (const line of stdout.split("\n")) {
    const [flag, refs] = line.split("\t");
    if (flag === undefined || refs === undefined || flag.length !== 1) continue;
    const to = refs.slice(refs.indexOf(":") + 1);
    updates.set(to, flag !== "!");
  }
  return updates;
}
