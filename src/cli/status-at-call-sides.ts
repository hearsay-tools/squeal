import { randomUUID } from "node:crypto";
import { existsSync } from "node:fs";
import { join } from "node:path";
import { commitFolderName } from "../core/checkout/commit-identity.js";
import { environmentFingerprint } from "../core/checkout/commit-places.js";
import {
  cacheCheckoutsDir,
  cacheCheckoutsRoot,
  gitCheckoutsDir,
} from "../core/checkout/location.js";
import { treePath } from "../core/checkout/marker.js";
import { withStores } from "../core/commit/at-keys-checkout.js";
import { selects } from "../core/commit/at-keys-narrow.js";
import type { CommitDaemonInput } from "../core/commit-side/client.js";
import { atOrder, changeOf, listingDone } from "../core/daemon/at-asks.js";
import { runGit } from "../core/fs/git.js";
import { testFileId } from "../core/keys/reverse-index.js";
import type { AbsolutePath, RelativePath } from "../core/types/common.js";
import type { TestFileRef } from "../core/types/keys.js";
import { askCommit, type CommitAsked, joinCommit, wakeCommit } from "./commit-daemon/ask.js";
import { idOf } from "./commit-daemon/worktree-id.js";
import type { AtArgs } from "./status-at.js";
import type { CallInput } from "./status-at-call.js";
import type { AtDaemons } from "./status-at-daemons.js";
import { uncommitted } from "./status-at-dirty.js";
import { type NowRead, SETTING_UP } from "./status-at-now-ask.js";
import { NOTHING, type SideQueue, unreached, worktreeTwice } from "./status-at-queue.js";

/*
 * Spec 023 D7.3 as amended 2026-11-21 (row 023-40c): the two sides of a
 * `status --at` call. With `--run`: the commit daemon's one ask with the
 * change and the named paths, and the working tree's files in its own
 * daemon, those the change and the call name at once, then those the
 * commit daemon selected (R1). With `--wait` alone: the commit daemon's
 * kept asks and the call's files it lists pending, found also once its
 * tree is gone while the store holds its rows.
 */

/**
 * `--run`: the commit side's ask and the working tree's side together. The
 * working tree runs at once the files the change and the call name with no
 * result now, then those the commit daemon selected, once it queued them
 * (R1). Review wave-23-third B1: "now" is what the worktree's daemon
 * answered (`now`); a side it did not answer by `askBy` queues nothing,
 * and its files read not queued with why.
 */
export async function queueBoth(
  input: CallInput,
  side: {
    readonly daemons: AtDaemons;
    readonly commit: CommitDaemonInput;
    readonly now: Promise<NowRead>;
    readonly bound: number;
    readonly askBy: number;
    readonly run: NonNullable<AtArgs["run"]>;
  },
): Promise<[CommitAsked, SideQueue]> {
  const { root, commit, paths } = input.place;
  const { daemons, bound, askBy } = side;
  const changed = await changedPaths(root, commit);
  const owner = randomUUID();
  let selected: (files: readonly TestFileRef[]) => void = () => {};
  const later = new Promise<readonly TestFileRef[]>((resolve) => {
    selected = resolve;
  });
  const atFiles = new Map<string, TestFileRef>();
  const queue = {
    daemons,
    deadline: bound,
    askBy: () => askBy,
    call: { lead: paths !== null },
    ask: true,
    started: true as const,
  };
  const worktree = async (): Promise<SideQueue> => {
    const read = await side.now;
    const now = read.side;
    const withoutNow = now.refs.filter((ref) => now.state(ref).state === "no result");
    const named = (ref: TestFileRef) => paths !== null && selects(paths, ref.path);
    // Row 023-68 (X3): the commit daemon's order (`atOrder`), so both sides run a file early.
    const ordered = (refs: readonly TestFileRef[]) => atOrder(paths ?? [], refs);
    const first = ordered(
      side.run.allMissing
        ? withoutNow
        : withoutNow.filter((ref) => changed.includes(ref.path) || named(ref)),
    );
    if (read.asked.kind === "read") {
      const chosen = later.then((files) => ordered(withoutNow.filter(takenBy(files))));
      return worktreeTwice({ ...queue, files: first }, root, chosen);
    }
    // Not answered: the files it would have taken, the commit daemon's present here among them.
    const ids = new Set(first.map(testFileId));
    const extra = (await later).filter(
      (ref) => !ids.has(testFileId(ref)) && existsSync(join(root, ref.path)),
    );
    const files = [...first, ...extra];
    const problem = read.asked.kind === "unserved" ? read.asked.problem : SETTING_UP;
    return files.length === 0 ? NOTHING : unreached(files, problem, read.late);
  };
  return Promise.all([
    askCommit({
      daemons,
      commit: side.commit,
      owner,
      changed,
      named: paths ?? [],
      allMissing: side.run.allMissing,
      askBy,
      deadline: bound,
      queued: (files) => {
        for (const ref of files) atFiles.set(testFileId(ref), ref);
        selected([...atFiles.values()]);
      },
    }).finally(() => selected([])),
    worktree(),
  ]);
}

/**
 * R1: the working tree's files the commit daemon's selection (`files` and
 * `withResult`) takes: those with one of its paths, in any project. Review
 * 0.1.609 B2: the join's recovery count uses this rule too, so it counts
 * what the `--run` it suggests queues.
 */
export function takenBy(selection: readonly TestFileRef[]): (ref: TestFileRef) => boolean {
  const paths = new Set(selection.map((ref) => ref.path));
  return (ref) => paths.has(ref.path);
}

/** D4.5's input: the paths `<commit>..HEAD` changes and the working tree's changes since HEAD. */
async function changedPaths(root: AbsolutePath, commit: string): Promise<RelativePath[]> {
  const out = await runGit(root, ["diff", "--name-only", "--no-renames", "-z", commit, "HEAD"]);
  const committed = out.split("\0").filter((path) => path !== "") as RelativePath[];
  return [...new Set([...committed, ...((await uncommitted(root)) ?? [])])];
}

/**
 * `--wait` alone: the commit worktree that serves this commit and
 * environment, or the one that did, gone now, whose daemon's rows the
 * store still holds; `null` when neither.
 */
async function joinedTree(
  daemons: AtDaemons,
  input: CommitDaemonInput,
  commonDir: AbsolutePath,
): Promise<AbsolutePath | null> {
  return daemons.find(input) ?? (await formerTree(input, commonDir));
}

/** `--wait` alone, the commit side: the daemon's asks and the call's files it lists pending. */
export async function joinedCommit(
  daemons: AtDaemons,
  input: CommitDaemonInput,
  commonDir: AbsolutePath,
  paths: readonly RelativePath[] | null,
  bounds: { readonly bound: number; readonly askBy: number },
): Promise<CommitAsked> {
  const { bound, askBy } = bounds;
  const tree = await joinedTree(daemons, input, commonDir);
  // Review 0.1.599 B4: the change's count is read only from an ask of this call's change.
  const changed = await changedPaths(input.root, input.commit).catch(() => null);
  const change = changed === null ? null : changeOf(changed);
  if (tree === null) return joinCommit(daemons, null, bound);
  // Row 023-94: a commit daemon whose listing never completed is woken first, as `--run` does.
  const unlisted = await withStores(
    commonDir,
    async (main) => main !== null && !listingDone(main, idOf(tree)),
  );
  if (unlisted) await wakeCommit(daemons, tree, askBy);
  const rows = await withStores(
    commonDir,
    async (main) => main?.testFileKeys.list(idOf(tree)) ?? [],
  );
  const listed = rows
    .filter((row) => row.pending !== null && row.pending !== undefined)
    .map((row) => row.testFile);
  // Review 0.1.599 B2: a named path no listed test file is at or under is a source path.
  const sources = (paths ?? []).filter(
    (path) => !rows.some((row) => selects([path], row.testFile.path)),
  );
  return joinCommit(daemons, tree, bound, { listed, paths, sources, change, askBy });
}

/** A commit worktree of this commit and environment whose tree is gone, if the store still holds its daemon's rows. */
async function formerTree(
  input: CommitDaemonInput,
  commonDir: AbsolutePath,
): Promise<AbsolutePath | null> {
  const name = commitFolderName(input.commit, environmentFingerprint(input.environment));
  const cacheRoot = input.cacheRoot ?? cacheCheckoutsRoot();
  const dirs = [cacheCheckoutsDir(cacheRoot, commonDir), gitCheckoutsDir(commonDir)];
  const trees = dirs.map((dir) => treePath(join(dir, name)));
  return withStores(commonDir, async (main) => {
    if (main === null) return null;
    return trees.find((tree) => main.testFileKeys.list(idOf(tree)).length > 0) ?? null;
  });
}
