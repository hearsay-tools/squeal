import { statusIdentity } from "../../../src/core/status/identity.js";
import type { Revision } from "../../../src/core/types/revision.js";
import type { DaemonLiveness, RevisionCommit } from "../../../src/core/types/status.js";
import { A, B, GIT_CASES, withGit } from "./git-cases.js";

/*
 * Row 032-12: `statusIdentity` over a `HEAD` (a git case's files), the
 * latest revision, the header's commit and the daemon's state.
 */

interface IdentityCase {
  readonly name: string;
  readonly git: string;
  readonly latest: {
    readonly number: number;
    readonly head: string | null;
    readonly dirty: boolean;
  } | null;
  readonly commit?: RevisionCommit;
  readonly daemon: "alive" | "down";
}

const IDENTITY_CASES: readonly IdentityCase[] = [
  { name: "no-revision", git: "branch-loose-ref", latest: null, daemon: "alive" },
  { name: "no-revision-unborn", git: "unborn", latest: null, daemon: "down" },
  {
    name: "alive-clean",
    git: "branch-loose-ref",
    latest: { number: 4, head: A, dirty: false },
    daemon: "alive",
  },
  {
    name: "alive-dirty",
    git: "branch-loose-ref",
    latest: { number: 4, head: A, dirty: true },
    daemon: "alive",
  },
  {
    name: "alive-commit-dirty",
    git: "branch-loose-ref",
    latest: { number: 4, head: A, dirty: false },
    commit: { head: A, sinceHead: 2, dirty: true },
    daemon: "alive",
  },
  {
    name: "down",
    git: "branch-loose-ref",
    latest: { number: 4, head: A, dirty: true },
    daemon: "down",
  },
  {
    name: "head-moved",
    git: "branch-loose-ref",
    latest: { number: 4, head: B, dirty: false },
    daemon: "alive",
  },
  {
    name: "head-moved-from-commit",
    git: "branch-loose-ref",
    latest: { number: 4, head: A, dirty: false },
    commit: { head: B, sinceHead: 0, dirty: false },
    daemon: "down",
  },
  {
    name: "commit-head-null-falls-back",
    git: "branch-loose-ref",
    latest: { number: 4, head: A, dirty: false },
    commit: { head: null, sinceHead: 0, dirty: true },
    daemon: "alive",
  },
  {
    name: "unborn-recorded",
    git: "unborn",
    latest: { number: 2, head: A, dirty: false },
    daemon: "alive",
  },
  {
    name: "no-git-recorded-null",
    git: "no-git",
    latest: { number: 2, head: null, dirty: true },
    daemon: "alive",
  },
  {
    name: "head-first-commit",
    git: "branch-loose-ref",
    latest: { number: 1, head: null, dirty: true },
    daemon: "alive",
  },
];

const daemonOf = (state: "alive" | "down"): DaemonLiveness =>
  state === "alive" ? { state, lastHeartbeatAt: 1 } : { state, since: null };

/** The `identity` lines. */
export function identityLines(): object[] {
  return IDENTITY_CASES.map((c) => {
    const git = GIT_CASES.find((g) => g.name === c.git);
    if (git === undefined) throw new Error(`no git case ${c.git}`);
    const latest =
      c.latest === null
        ? null
        : ({
            worktreeId: "w",
            createdAt: 0,
            trigger: "watch",
            changes: [],
            ...c.latest,
          } as Revision);
    const output = withGit(git.files, git.root ?? ".", (root) =>
      statusIdentity(root, latest, c.commit, daemonOf(c.daemon)),
    );
    return {
      kind: "identity",
      name: c.name,
      input: {
        files: git.files,
        root: git.root ?? ".",
        latest: c.latest,
        ...(c.commit === undefined ? {} : { commit: c.commit }),
        daemon: c.daemon,
      },
      output,
    };
  });
}
