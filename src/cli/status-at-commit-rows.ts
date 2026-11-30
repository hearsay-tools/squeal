import { selects } from "../core/commit/at-keys-narrow.js";
import { committedBlobs } from "../core/commit/tree.js";
import { daemonFacts } from "../core/commit-side/daemon.js";
import { decide } from "../core/commit-side/side.js";
import { runGit } from "../core/fs/git.js";
import { testFileId } from "../core/keys/reverse-index.js";
import type { AbsolutePath, RelativePath, WorktreeId } from "../core/types/common.js";
import type { TestFileRef } from "../core/types/keys.js";
import type { Store } from "../core/types/store.js";
import type { CommitAsked } from "./commit-daemon/ask.js";
import { idOf } from "./commit-daemon/worktree-id.js";
import { listingOutage } from "./remote-outage-text.js";
import type { CommitSide } from "./status-at-commit.js";
import type { SideState } from "./status-at-report.js";
import { statusWords } from "./status-at-side-words.js";

/*
 * Spec 023 D7.3 as amended 2026-11-21 (row 023-40c): the commit side of a
 * `status --at --run` (or `--wait`) call, read from its commit daemon,
 * with no keying in the call. The files are the ones the daemon lists at
 * the commit that the call's paths select (and, for a named path that is
 * no test file, the files that read it there); each is read at its live
 * key, the daemon's row in the shared store, so a file whose run observed
 * new inputs reads at its completed key (review wave-23 B3, without a
 * second keying). A result the commit daemon stored reads origin
 * `commit`. While the daemon still installs or starts, a file has no key
 * yet: `no result (setting up)`. A failed setup reads `not run` with its
 * text (R3). With `--run`, a file with no result the change did not
 * select reads so (R8).
 */

export interface RowsInput {
  /** The user's worktree: git reads the commit there. */
  readonly root: AbsolutePath;
  readonly commit: string;
  /** The call's paths, relative to the root; `null` for every test file. */
  readonly paths: readonly RelativePath[] | null;
  /** The caller's worktree, for the origin of its own results. */
  readonly own: WorktreeId;
  readonly asked: CommitAsked;
  /**
   * `--run`, or (row 023-61, W5) `--wait` alone with a kept wide ask of
   * the call's own change (`joinSelects`): a file with no result that no
   * queued ask holds was not selected by the change.
   */
  readonly selection: boolean;
}

/**
 * Row 023-61 (W5): whether `--wait` alone knows the change's selection: a
 * kept ask of the call's own change (`change`) named no path, so its files
 * are every file the change selects with no result at the commit. An ask
 * narrowed by paths, another caller's change, or a daemon that does not
 * tell what an ask named proves nothing.
 */
export function joinSelects(asked: CommitAsked): boolean {
  const { change } = asked;
  if (change === null) return false;
  return asked.asks.some(
    (ask) => ask.phase === "queued" && ask.change === change && ask.named?.length === 0,
  );
}

/** The commit side as its daemon keys it now, or as it stands while the daemon sets up. */
export async function rowsSide(
  main: Store | null,
  input: RowsInput,
): Promise<{ readonly at: CommitSide; readonly state: (ref: TestFileRef) => SideState }> {
  const { asked, paths } = input;
  const tree = asked.root;
  const treeId = tree === null ? null : idOf(tree);
  const rows = main === null || treeId === null ? [] : main.testFileKeys.list(treeId);
  const sources = new Map<RelativePath, TestFileRef[]>();
  const add = (path: RelativePath, refs: readonly TestFileRef[]) =>
    sources.set(path, [
      ...new Map([...(sources.get(path) ?? []), ...refs].map((r) => [testFileId(r), r])).values(),
    ]);
  for (const ask of asked.asks)
    for (const [path, refs] of Object.entries(ask.readers)) add(path as RelativePath, refs);
  // Review 0.1.599 B2: `--wait` alone, the readers of its paths the commit daemon told.
  for (const [path, refs] of asked.readers ?? []) add(path, refs);
  const read = new Set([...sources.values()].flat().map(testFileId));
  const refs = rows
    .map((row) => row.testFile)
    .filter((ref) => paths === null || selects(paths, ref.path) || read.has(testFileId(ref)));
  const committed = await committedBlobs(input.root, input.commit);
  const facts = daemonFacts(main, {
    commit: input.commit,
    asked,
    treeId,
    rows,
    inCommit: (path) => committed.has(path),
    selection: input.selection,
    outageOf: listingOutage,
  });
  // Row 023-73 (Y3): the test files that differ between the commit and the working tree.
  const differs = await differsAt(input.root, input.commit);
  const marked = (ref: TestFileRef, side: SideState): SideState =>
    (side.state === "pass" || side.state === "fail") && differs.has(ref.path)
      ? { ...side, changedSince: true }
      : side;
  const words = { commit: input.commit, own: input.own };
  const state = (ref: TestFileRef): SideState =>
    marked(ref, statusWords(decide(facts.side, facts.file(ref)), words));
  const at: CommitSide = {
    refs,
    state,
    checkoutMs: null,
    inputCheckMs: null,
    changed: facts.side.setup?.phase === "changed" ? facts.side.setup.changed : null,
    failure: null,
    sources,
  };
  return { at, state };
}

/**
 * Row 023-73 (Y3): the tracked paths whose working-tree content differs
 * from `commit`'s, staged or not; none when git cannot tell, so no line
 * claims a version it did not check.
 */
async function differsAt(root: AbsolutePath, commit: string): Promise<ReadonlySet<RelativePath>> {
  const out = await runGit(root, ["diff", "--name-only", "--no-renames", "-z", commit, "--"]).catch(
    () => "",
  );
  return new Set(out.split("\0").filter((path) => path !== "") as RelativePath[]);
}
