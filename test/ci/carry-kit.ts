import { execFileSync } from "node:child_process";
import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { carryStateOf, headTree } from "../../src/core/ci/export-carry-state.js";
import type { ToTree } from "../../src/core/ci/select-compare.js";
import { decodeBundle, type ResultsBundle } from "../../src/core/store/transfer-bundle.js";
import type { AbsolutePath } from "../../src/core/types/common.js";
import { exportOf, git } from "../shared/remote.js";
import type { SelectRepo } from "./select-kit.js";

/*
 * Spec 018 D40 (row 018-93): helpers for carry-forward tests over
 * `select-kit`'s scratch repository: an export of HEAD with its
 * `carryState`, and a push that replaces the previous one, whose commit
 * then leaves the repository as a pull request's overwritten merge
 * commit does.
 */

/** HEAD's tree, or a failed test. */
export async function treeHere(root: string): Promise<ToTree> {
  const tree = await headTree(root as AbsolutePath);
  if (typeof tree === "string") throw new Error(tree);
  return tree;
}

/** The whole bundle `partial` makes at `commit`, as an export file holds it. */
export function fullBundle(commit: string, partial: Partial<ResultsBundle>): ResultsBundle {
  const bundle = decodeBundle(exportOf(commit, partial));
  if (typeof bundle === "string") throw new Error(bundle);
  return bundle;
}

/** An export of HEAD holding `partial` and its `carryState`, as `name` in the scratch; its path. */
export async function exportWithState(
  repo: SelectRepo,
  name: string,
  partial: Partial<ResultsBundle>,
  carry = true,
): Promise<string> {
  const commit = git(repo.root, ["rev-parse", "HEAD"]);
  const tree = await treeHere(repo.root);
  const state = carryStateOf(fullBundle(commit, partial), tree);
  if (typeof state === "string") throw new Error(state);
  const header = fullBundle(commit, {}).header;
  return repo.exportFile(name, commit, {
    ...partial,
    header: { ...header, carry },
    carryState: state,
  });
}

/**
 * The next push: HEAD amended with `changes` (a `null` text deletes), the
 * commit it replaced dropped from the object store; the new commit.
 */
export function nextPush(
  repo: { readonly root: string },
  changes: Readonly<Record<string, string | null>>,
): string {
  const before = git(repo.root, ["rev-parse", "HEAD"]);
  for (const [path, text] of Object.entries(changes)) {
    const file = join(repo.root, path);
    if (text === null) rmSync(file);
    else {
      mkdirSync(dirname(file), { recursive: true });
      writeFileSync(file, text);
    }
  }
  git(repo.root, ["add", "-A"]);
  git(repo.root, ["commit", "-q", "--amend", "--allow-empty", "-m", "push"]);
  git(repo.root, ["reflog", "expire", "--expire=now", "--all"]);
  git(repo.root, ["gc", "-q", "--prune=now"]);
  let gone = false;
  try {
    execFileSync("git", ["cat-file", "-e", `${before}^{commit}`], {
      cwd: repo.root,
      stdio: "ignore",
    });
  } catch {
    gone = true;
  }
  if (!gone) throw new Error(`commit ${before} is still in the repository`);
  return git(repo.root, ["rev-parse", "HEAD"]);
}
