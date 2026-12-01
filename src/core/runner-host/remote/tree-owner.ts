import { randomBytes } from "node:crypto";
import { readFileSync } from "node:fs";
import { mkdir, readdir, rename, rm, writeFile } from "node:fs/promises";
import { basename, dirname, join } from "node:path";
import { locked } from "./tree-lock.js";

/*
 * Spec 026 D16.4 (row 026-47): a shareable machine keeps one tree per
 * repository, and worktrees of that repository hold it in turn. The tree
 * directory records its owner in `owner.json`. The first `tree` request of
 * a connect names the claimant; when the recorded owner is another
 * worktree, the host removes what the last owner left before anything
 * lists or runs: every path under `root/` the incoming entries do not
 * name (never the root's `.git`, never a `node_modules` directory), and
 * the contents of `tmp/` and of `runs/`. A file a test of the last owner
 * created, a `coverage/` or `.pytest_cache` directory, therefore never
 * reaches the claimant's `testFiles()` or 026-38's remote-only refusal.
 *
 * D16.1: on a shareable machine (`sole`) the tree is the only one there;
 * at the first attach of a new owner, the other `trees/*` directories (an
 * older machine's per-worktree trees) are removed.
 */

/** The claimant of a tree, as the first `tree` request names it. */
export interface TreeOwner {
  readonly worktreeId: string;
  /** D16.1: the tree is the machine's only one (a shareable machine); others under `trees/` go. */
  readonly sole?: boolean;
}

/** A host's hold of a tree: the owner its attach recorded, and that hand-over's mark. */
export interface TreeHold {
  readonly worktreeId: string;
  /** Random, written once per hand-over: no two hand-overs share one. */
  readonly mark: string;
}

/** What a hand-over did, and the hold the claimant has now. */
export interface HandOver {
  /** The recorded owner differed: the leftovers of the last one were removed. */
  readonly switched: boolean;
  /** How many paths under `root/` it removed. */
  readonly deleted: number;
  readonly hold: TreeHold;
}

/** Directories under `tmp/` the connect makes before the host starts (D8.2, D9): emptied, kept. */
const KEPT_TMP: ReadonlySet<string> = new Set(["coverage"]);

/**
 * Brings the tree at `root` (its directory is `dirname(root)`) to `owner`:
 * removes the last owner's leftovers when it was another worktree, the
 * other trees when `owner.sole`, and records `owner`. `given`: the paths
 * of the incoming entries. `live(name)`: whether the run directory `name`
 * is a running host's, which stays. No recorded owner (a new tree) removes
 * nothing under `root/`.
 */
export async function handOver(
  root: string,
  owner: TreeOwner,
  given: ReadonlySet<string>,
  live: (name: string) => boolean,
): Promise<HandOver> {
  // Review 0.1.721: attaches of one tree take turns, so two hosts of one worktree that attach
  // at once end with one mark, and a second claimant reads the record the first one wrote.
  return locked(join(dirname(root), "owner.lock"), () => handOverInTurn(root, owner, given, live));
}

/** `handOver` while this host holds the tree's `owner.lock`. */
async function handOverInTurn(
  root: string,
  owner: TreeOwner,
  given: ReadonlySet<string>,
  live: (name: string) => boolean,
): Promise<HandOver> {
  const state = dirname(root);
  const at = join(state, "owner.json");
  const before = readRecord(at);
  if (before !== null && before.worktreeId !== "" && before.worktreeId === owner.worktreeId) {
    if (before.mark !== null) {
      return {
        switched: false,
        deleted: 0,
        hold: { worktreeId: owner.worktreeId, mark: before.mark },
      };
    }
    const mark = randomBytes(8).toString("hex");
    await writeRecord(at, { worktreeId: owner.worktreeId, mark });
    return { switched: false, deleted: 0, hold: { worktreeId: owner.worktreeId, mark } };
  }
  const mark = randomBytes(8).toString("hex");
  const switched = before !== null;
  if (switched) {
    // Row 026-96: invalidate the previous owner's hold before sweeping or removing other trees.
    await writeRecord(at, { worktreeId: "", taking: owner.worktreeId, mark });
  }
  if (owner.sole === true) await removeOtherTrees(state);
  let deleted = 0;
  if (switched) {
    deleted = await sweep(root, given);
    await empty(
      join(state, "tmp"),
      (name) => KEPT_TMP.has(name),
      () => false,
    );
    await empty(join(state, "runs"), () => false, live);
  }
  await writeRecord(at, { worktreeId: owner.worktreeId, mark });
  return { switched, deleted, hold: { worktreeId: owner.worktreeId, mark } };
}

/** Whether `owner.json` beside `root` still holds exactly `hold`. Unreadable: false. */
export function holds(root: string, hold: TreeHold): boolean {
  const record = readRecord(join(dirname(root), "owner.json"));
  return (
    record !== null &&
    record.worktreeId !== "" &&
    record.worktreeId === hold.worktreeId &&
    record.mark !== null &&
    record.mark === hold.mark
  );
}

/** The worktree id `owner.json` at `at` names; `null` when absent, unreadable, or a hand-over is in progress. */
export function readOwner(at: string): string | null {
  const record = readRecord(at);
  return record !== null && record.worktreeId !== "" ? record.worktreeId : null;
}

interface OwnerRecord {
  readonly worktreeId: string;
  readonly mark: string | null;
}

function readRecord(at: string): OwnerRecord | null {
  try {
    const value = JSON.parse(readFileSync(at, "utf8")) as {
      worktreeId?: unknown;
      mark?: unknown;
    } | null;
    if (value === null || typeof value !== "object" || typeof value.worktreeId !== "string") {
      return null;
    }
    const mark = typeof value.mark === "string" && value.mark !== "" ? value.mark : null;
    return { worktreeId: value.worktreeId, mark };
  } catch {
    return null;
  }
}

async function writeRecord(at: string, payload: Record<string, string>): Promise<void> {
  const next = `${at}.${process.pid}.${randomBytes(4).toString("hex")}.squeal-part`;
  await writeFile(next, `${JSON.stringify(payload)}\n`);
  await rename(next, at);
}

/**
 * Removes every path under `root` that `given` does not name, but `.git`
 * at the top and every `node_modules` directory, at any depth; a directory
 * left empty goes too, unless an entry lies in it. Answers how many it removed.
 */
async function sweep(root: string, given: ReadonlySet<string>): Promise<number> {
  const parents = new Set<string>();
  for (const path of given) {
    for (let at = path.lastIndexOf("/"); at > 0; at = path.lastIndexOf("/", at - 1))
      parents.add(path.slice(0, at));
  }
  let deleted = 0;
  /** Whether `rel` holds nothing that stays. */
  const walk = async (rel: string): Promise<boolean> => {
    const dir = rel === "" ? root : join(root, rel);
    const found = await readdir(dir, { withFileTypes: true }).catch(() => []);
    let kept = false;
    for (const entry of found) {
      const path = rel === "" ? entry.name : `${rel}/${entry.name}`;
      if (entry.name === "node_modules" || (rel === "" && entry.name === ".git")) kept = true;
      // A link is removed as a link: its target is never followed.
      else if (entry.isDirectory()) {
        if ((await walk(path)) && !parents.has(path)) {
          await rm(join(root, path), { recursive: true, force: true });
          deleted += 1;
        } else kept = true;
      } else if (given.has(path)) kept = true;
      else {
        await rm(join(root, path), { force: true });
        deleted += 1;
      }
    }
    return !kept;
  };
  await walk("");
  return deleted;
}

/**
 * Removes what `dir` holds: a name `kept` names is emptied and stays, a
 * name `live` names stays as it is. Absent `dir`: nothing.
 */
async function empty(
  dir: string,
  kept: (name: string) => boolean,
  live: (name: string) => boolean,
): Promise<void> {
  const found = await readdir(dir, { withFileTypes: true }).catch(() => []);
  for (const entry of found) {
    if (live(entry.name)) continue;
    const at = join(dir, entry.name);
    if (entry.isDirectory() && kept(entry.name)) {
      await empty(
        at,
        () => false,
        () => false,
      );
      continue;
    }
    await rm(at, { recursive: true, force: true });
  }
  await mkdir(dir, { recursive: true });
}

/** D16.1: removes every directory under `trees/` beside the tree directory `state`. */
async function removeOtherTrees(state: string): Promise<void> {
  const trees = dirname(state);
  const own = basename(state);
  for (const name of await readdir(trees).catch(() => [] as string[])) {
    if (name !== own) await rm(join(trees, name), { recursive: true, force: true });
  }
}
