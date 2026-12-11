import { posix } from "node:path";
import { POLICY_FILE } from "../daemon/policy.js";
import type { UnmatchedInputs } from "../keys/closure.js";
import { readDaemonNotes } from "../notes.js";
import type { WorktreeId } from "../types/common.js";
import type { Policy } from "../types/policy.js";
import type { Store } from "../types/store.js";

/**
 * One note per policy `inputs` entry that selects nothing, in the shape of
 * the daemon's policy notes (review wave 4.5, S5). The matching rule goes
 * with a key, the usual mistake: a bare file name matches a file at the root
 * only.
 */
export function unmatchedInputNotes(
  unmatched: UnmatchedInputs,
  testFiles: number,
  unlistedDirs: readonly string[] = [],
): string[] {
  // With no test file listed (none yet, or the listing failed), every key
  // would read as matching none, which is not true (lessons, defect 13 probe).
  // Row 005-153: likewise a key under a project that lists none now (an unallowed
  // container, a missing environment), while other projects list theirs.
  const unlisted = (glob: string) =>
    unlistedDirs.some((dir) => glob === dir || glob.startsWith(`${dir}/`));
  const keys = testFiles === 0 ? [] : unmatched.testGlobs.filter((glob) => !unlisted(glob));
  return [
    ...keys.map(
      (glob) =>
        `${POLICY_FILE}: inputs key "${glob}" matches no test file; keys and input globs ` +
        "match worktree-relative paths from the start, so write " +
        `"**/${glob}" for a file in any directory`,
    ),
    ...unmatched.inputGlobs.map((glob) =>
      glob.startsWith("!")
        ? `${POLICY_FILE}: inputs glob "${glob}" removes no file the globs before it select`
        : `${POLICY_FILE}: inputs glob "${glob}" matches no file`,
    ),
  ];
}

/**
 * Row 005-153: the directories of the configured pytest, node:test and Jest
 * projects under which no file of `testFiles` lies, worktree-relative. A
 * project at the root is never one: any listed file lies under it.
 */
export function unlistedProjectDirs(policy: Policy, testFiles: readonly string[]): string[] {
  const dirs = [
    ...policy.pytest.map((project) => project.cwd),
    ...policy.nodeTest.map((project) => project.cwd),
    ...policy.jest.map((project) => project.cwd ?? posix.dirname(project.config)),
  ].map((cwd) => (cwd === undefined ? "" : posix.normalize(cwd).replace(/\/+$/, "")));
  const unlisted = dirs.filter(
    (dir) => dir !== "" && dir !== "." && !testFiles.some((file) => file.startsWith(`${dir}/`)),
  );
  return [...new Set(unlisted)];
}

/** Texts of the worktree's persisted notes, to skip one an earlier daemon already wrote. */
export function persistedNoteTexts(store: Store, worktreeId: WorktreeId): Set<string> {
  return new Set(readDaemonNotes(store, worktreeId).map((note) => note.text));
}
