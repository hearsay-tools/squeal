import { statSync } from "node:fs";
import { join, posix } from "node:path";
import { lastScannedBy } from "../core/daemon/bootstrapped.js";
import { readPolicy } from "../core/daemon/policy.js";
import { runsVitest } from "../core/daemon/runner.js";
import { createInputMatcher } from "../core/keys/glob.js";
import { compileTestPatterns } from "../core/keys/test-patterns.js";
import { readListing } from "../core/state/listing-facts.js";
import { dormantUnlisted, readRemoteFacts } from "../core/status/remote-status.js";
import { shellWord } from "../core/text.js";
import type { AbsolutePath, WorktreeId } from "../core/types/common.js";
import type { Policy } from "../core/types/policy.js";
import { type ListedProject, listedKinds, projectsOf } from "../core/types/runner-kinds.js";
import type { Store } from "../core/types/store.js";
import type { TestFileKeyRecord } from "../core/types/store-records.js";
import {
  blockedContainerForPath,
  blockedContainerNote,
  projectSelects,
} from "./container-blocked.js";
import { listingOutage, outageText, recoveryText } from "./remote-outage-text.js";

/** A path `retry` found no key for: `rel` from the root, `shown` as the reply names it, `given` as the command did. */
export interface NotKeyedPath {
  readonly root: AbsolutePath;
  readonly worktreeId: WorktreeId;
  readonly rel: string | null;
  readonly shown: string;
  readonly given: string;
  /** Row 005-156: the environment `containers.json` is found by; absent, this process's. */
  readonly env?: NodeJS.ProcessEnv;
}

/**
 * Why a path has no keyed test file, and whether that is because no listed
 * revision holds it yet. A failed global setup (001-382) has no key: the
 * next run of its project clears it, which an edit or `run --all` starts.
 * Row 011-134 (gh-76, 011 C5): a missing path and a file that may be a test
 * file in a revision the daemon has not listed yet each get their own line;
 * the printed wait names the path as given, so it resolves from the same
 * directory.
 */
export function notKeyed(
  store: Store,
  { root, worktreeId, rel, shown, given, env }: NotKeyedPath,
  keys: readonly TestFileKeyRecord[],
): { readonly text: string; readonly unlisted?: true } {
  const setup = store.knownStates
    .list(worktreeId)
    .some((s) => s.check.kind === "setup" && s.outcome === "fail" && s.check.testPath === rel);
  if (setup) {
    return {
      text: `Not retried: ${shown} is a global setup, which has no inputs to retry at; its FAIL clears when a run of its project starts, as the next edit or squeal run --all does.`,
    };
  }
  const why = rel === null ? null : unkeyedPath(store, worktreeId, root, rel, keys);
  if (why?.kind === "missing") {
    return { text: `Not retried: ${shown} does not exist in this worktree.` };
  }
  // Row 026-31 (gh-278): a recorded remote outage that keeps the worktree's files from being listed.
  const outage =
    rel === null || why === null || why.kind === "unlisted-name"
      ? null
      : listingOutage(store, worktreeId, keys, [rel]);
  if (outage !== null) {
    return {
      unlisted: true,
      text:
        `Not listed yet: ${shown} has no key because ${outageText(outage)}, so it has nothing to retry; ` +
        // Review 0.1.676 S1: a refused disk's known check replaces the generic "not known".
        `${recoveryText("squeal", shellWord(given), false, outage)}.`,
    };
  }
  if (why?.kind === "unlisted") {
    return {
      unlisted: true,
      text:
        `Not listed yet: ${shown} has no key because ${why.clause}, so it has nothing to retry; ` +
        "a new test file is queued once its revision is listed, without a retry. " +
        `squeal status --wait 60000 ${shellWord(given)} waits for that listing and its result.`,
    };
  }
  // Row 005-156: a file of a container project its target keeps unlisted (spec 027 D4.2).
  const container =
    why?.kind === "other" && rel !== null
      ? blockedContainerForPath(root, rel, readPolicy(root), env)
      : null;
  if (container !== null) {
    return { text: `Not retried: ${shown} ${blockedContainerNote(container)}.` };
  }
  return { text: `Not retried: ${shown} is not a test file Squeal has keyed in this worktree.` };
}

/**
 * `missing`, no file at `rel`; `unlisted`, a file that may be a test file
 * and that no listed revision holds yet, with the clause naming the
 * revision; `other`, a file the daemon listed and did not key;
 * `unlisted-name`, one no runner built here can list (row 026-31: no
 * remote outage explains it). A file is new to the listing when it changed
 * (its ctime) after the newest listed revision was recorded and after the
 * daemon that listed it started; with neither time known it reads as listed,
 * as before this row.
 */
function unkeyedPath(
  store: Store,
  worktreeId: WorktreeId,
  root: AbsolutePath,
  rel: string,
  keys: readonly TestFileKeyRecord[],
  policy: Policy = readPolicy(root),
):
  | { readonly kind: "missing" | "other" | "unlisted-name" }
  | { readonly kind: "unlisted"; readonly clause: string } {
  const stat = statSync(join(root, rel), { throwIfNoEntry: false });
  if (stat === undefined) return { kind: "missing" };
  if (!stat.isFile() || !mayList(root, rel, policy)) return { kind: "unlisted-name" };
  // Row 025-47: the listing facts alone, never the whole header (its every state, read per path).
  const header = readListing(store, worktreeId, keys);
  if (!header.testFilesListed) {
    // Spec 026 D14.6: a dormant remote is why, not a start still going on; D21.4: or a lease wait.
    const clause =
      header.remoteState === "dormant"
        ? dormantUnlisted(readRemoteFacts(store, worktreeId))
        : "the daemon has not listed this worktree's test files yet";
    return { kind: "unlisted", clause };
  }
  const pending = header.runnerPartPending;
  const listed = pending ? (header.refinedRevision as number) : header.revision;
  // The daemon that finished its start scan listed what was on disk then (`lastScannedBy`).
  // Read before the revision, as before row 011-339: no read transaction holds the two together.
  const scanned = lastScannedBy(store, worktreeId);
  const times = [store.revisions.get(worktreeId, listed)?.createdAt, scanned ?? undefined].filter(
    (t): t is number => t !== undefined && Number.isFinite(t),
  );
  if (times.length === 0 || stat.ctimeMs <= Math.max(...times)) return { kind: "other" };
  return {
    kind: "unlisted",
    clause: pending
      ? `revision ${header.revision} is not listed yet`
      : `it changed after revision ${header.revision}, the newest the daemon listed`,
  };
}

/**
 * Row 011-206 (gh-83, 011 C15): whether `rel`, a path no listed test file
 * has, is a test file Squeal does not run: a file with a test file's name
 * (`testFileName`) that `notKeyed` reads as not keyed, so neither missing
 * nor in a revision the daemon has not listed yet.
 */
export function notRunTestFile(
  store: Store,
  worktreeId: WorktreeId,
  root: AbsolutePath,
  rel: string,
  keys: readonly TestFileKeyRecord[],
  policy: Policy = readPolicy(root),
): boolean {
  if (!testFileName(root, rel, policy)) return false;
  const { kind } = unkeyedPath(store, worktreeId, root, rel, keys, policy);
  return kind === "other" || kind === "unlisted-name";
}

/**
 * Row 011-443 (gh-142): whether `rel`, a path no listed test file has, is a
 * file with a test file's name in a revision the daemon has not listed yet
 * (`notKeyed`'s `unlisted`): a new test file, whose readers it never selects.
 */
export function unlistedTestFile(
  store: Store,
  worktreeId: WorktreeId,
  root: AbsolutePath,
  rel: string,
  keys: readonly TestFileKeyRecord[],
  policy: Policy = readPolicy(root),
): boolean {
  if (!testFileName(root, rel, policy)) return false;
  return unkeyedPath(store, worktreeId, root, rel, keys, policy).kind === "unlisted";
}

/**
 * Whether a runner built here may list `rel`: a node:test or pytest
 * project's `include` minus its `exclude`, from its `cwd`, as the adapters
 * match them; or, with Vitest built (003 D7), any file policy
 * `vitest.exclude` keeps, since only Vitest reads its own patterns.
 */
function mayList(root: AbsolutePath, rel: string, policy: Policy): boolean {
  if (listedProjects(policy).some((project) => projectSelects(project, rel))) return true;
  return runsVitest(root, policy) && !createInputMatcher(policy.vitest.exclude)(rel);
}

/**
 * Vitest's default `include` (vitest.dev/config/include), read by the
 * compiler `ci select` shares (spec 018 D36), extglob and dotfiles as
 * Vitest reads them.
 */
const VITEST_INCLUDE = compileTestPatterns({ include: ["**/*.{test,spec}.?(c|m)[jt]s?(x)"] });

/**
 * Row 011-206: whether `rel` has a test file's name: a node:test or pytest
 * project's `include` takes it in, its `exclude` aside; or, with Vitest
 * built, Vitest's default `include` or policy `vitest.exclude` does, since
 * the CLI cannot read Vitest's own patterns (gh-83's file was kept out by
 * its `vitest.config.ts`).
 */
function testFileName(root: AbsolutePath, rel: string, policy: Policy): boolean {
  const others = listedProjects(policy);
  if (others.some((project) => includes(project, rel))) return true;
  if (!runsVitest(root, policy)) return false;
  if (typeof VITEST_INCLUDE !== "function") throw new Error(VITEST_INCLUDE.unsupported);
  return VITEST_INCLUDE(rel) || createInputMatcher(policy.vitest.exclude)(rel);
}

type ProjectPolicy = ListedProject<"node-test" | "pytest">;

function listedProjects(policy: Policy): ProjectPolicy[] {
  const projects: ProjectPolicy[] = [];
  for (const kind of listedKinds(policy)) {
    // Jest left out: row 011-452
    if (kind === "jest") continue;
    projects.push(...projectsOf(policy, kind));
  }
  return projects;
}

function includes(project: ProjectPolicy, rel: string): boolean {
  const from = projectPath(project, rel);
  // Outside the project only when the first segment is exactly `..`: `..x.test.ts` is inside.
  if (from === ".." || from.startsWith("../")) return false;
  return createInputMatcher(project.include)(from);
}

function projectPath(project: ProjectPolicy, rel: string): string {
  return posix.relative(project.cwd ?? "", rel);
}
