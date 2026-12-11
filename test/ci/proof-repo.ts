import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import type { ResultsBundle } from "../../src/core/store/transfer-bundle.js";
import { exportOf, git } from "../shared/remote.js";

/*
 * Spec 018 D41 (row 018-90): a scratch repository whose commits `ci proof`
 * compares, and results refs written into it by hand.
 */

export interface ProofRepo {
  readonly root: string;
  /** Writes `files` (a `null` text deletes) and commits; the new commit. */
  commit(files: Readonly<Record<string, string | null>>): string;
  /** Writes `refs/squeal/<commit>` (or under `prefix`) holding an export of `commit`. */
  publish(commit: string, overrides?: Partial<ResultsBundle>, prefix?: string): void;
  /** Writes an export of `commit` to `name` in the repository's directory, untracked. */
  exportFile(name: string, commit: string, overrides?: Partial<ResultsBundle>): void;
  readonly cleanup: () => void;
}

export function proofRepo(files: Readonly<Record<string, string>>): ProofRepo & { base: string } {
  const dir = mkdtempSync(join("/tmp", "squeal-proof-"));
  const root = join(dir, "repo");
  mkdirSync(root);
  git(root, ["init", "-q", "-b", "main"]);
  const commit = (changes: Readonly<Record<string, string | null>>) => {
    for (const [path, text] of Object.entries(changes)) {
      const file = join(root, path);
      if (text === null) rmSync(file);
      else {
        mkdirSync(dirname(file), { recursive: true });
        writeFileSync(file, text);
      }
    }
    git(root, ["add", "-A", "--", ...Object.keys(changes)]);
    git(root, ["commit", "-q", "--allow-empty", "-m", "c"]);
    return git(root, ["rev-parse", "HEAD"]);
  };
  const publish = (sha: string, overrides: Partial<ResultsBundle> = {}, prefix = "refs/squeal") => {
    const file = join(dir, `export-${sha}.json.gz`);
    writeFileSync(file, exportOf(sha, overrides));
    const id = git(root, ["hash-object", "-w", file]);
    const tree = gitInput(root, ["mktree"], `100644 blob ${id}\tsqueal-results.json.gz\n`);
    const results = git(root, ["commit-tree", tree, "-m", "results"]);
    git(root, ["update-ref", `${prefix}/${sha}`, results]);
  };
  const exportFile = (name: string, sha: string, overrides: Partial<ResultsBundle> = {}) =>
    writeFileSync(join(root, name), exportOf(sha, overrides));
  const base = commit(files);
  return {
    root,
    base,
    commit,
    publish,
    exportFile,
    cleanup: () => rmSync(dir, { recursive: true, force: true }),
  };
}

function gitInput(cwd: string, args: readonly string[], input: string): string {
  return execFileSync("git", args, { cwd, input, encoding: "utf8" }).trim();
}
