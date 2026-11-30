import { existsSync } from "node:fs";
import { join } from "node:path";
import type { KeyedFile } from "../commit/at-keys-checkout.js";
import { heldAt } from "../commit/held.js";
import type { AbsolutePath, RelativePath } from "../types/common.js";

/**
 * D4.9 (review wave-7 B6): the first path a file's closure reads that git
 * does not hold at the commit and that is there to read: in the checkout
 * (the install made it), or in the user's worktree untracked at `HEAD` (a
 * generated input the checkout lacks). A path absent from both, a
 * resolution candidate or a snapshot not written yet, reads absent at the
 * commit as here: no reason. `null` when none. Row 023-08: `copied`
 * names the paths a proof side wrote into the checkout on purpose.
 */
export async function needsOf(input: {
  readonly root: AbsolutePath;
  readonly commit: string;
  readonly tree: AbsolutePath;
  readonly copied?: ReadonlySet<RelativePath>;
  /** Row 023-42 (review 0.1.597 B3): each git read ends by this many ms; the default ceiling otherwise. */
  readonly within?: () => number;
}): Promise<(file: KeyedFile) => string | null> {
  const { root, tree } = input;
  // Row 023-48 (V1): a path under a tracked symlink is held as the link resolves at each commit.
  const atCommit = await heldAt(root, input.commit, input.within?.());
  const atHead = await heldAt(root, "HEAD", input.within?.());
  return (file) => {
    if (!("key" in file.at)) return null;
    for (const path of file.at.loads ?? []) {
      if (atCommit.has(path) || input.copied?.has(path) === true) continue;
      const generated = !atHead.has(path) && existsSync(join(root, path));
      if (existsSync(join(tree, path)) || generated) return path;
    }
    return null;
  };
}
