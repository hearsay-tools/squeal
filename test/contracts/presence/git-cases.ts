import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { readGitHead } from "../../../src/core/status/git-head.js";
import type { AbsolutePath } from "../../../src/core/types/common.js";

/*
 * Row 032-12: `readGitHead` over git dirs written file by file (no git is
 * spawned). A file whose text is `null` is made a directory.
 */

export const A = "1111111111111111111111111111111111111111";
export const B = "2222222222222222222222222222222222222222";
const C = "3333333333333333333333333333333333333333";
const LONG = "4".repeat(64);
const HEX = "abcdef0123456789abcdef0123456789abcdef01";

export type Files = Readonly<Record<string, string | null>>;

interface GitCase {
  readonly name: string;
  readonly files: Files;
  /** The worktree root, relative to the fixture. */
  readonly root?: string;
}

const head = (text: string, more: Files = {}): Files => ({ ".git/HEAD": text, ...more });
const linked = (more: Files): Files => ({
  ".git/HEAD": `${A}\n`,
  "wt/.git": "gitdir: ../.git/worktrees/wt\n",
  ".git/worktrees/wt/commondir": "../..\n",
  ...more,
});
const PACKED = `# pack-refs with: peeled fully-peeled sorted\n${B} refs/heads/main\n^${C}\n`;

export const GIT_CASES: readonly GitCase[] = [
  {
    name: "branch-loose-ref",
    files: head("ref: refs/heads/main\n", { ".git/refs/heads/main": `${A}\n` }),
  },
  {
    name: "branch-packed-ref",
    files: head("ref: refs/heads/main\n", { ".git/packed-refs": PACKED }),
  },
  {
    name: "branch-loose-over-packed",
    files: head("ref: refs/heads/main", { ".git/refs/heads/main": A, ".git/packed-refs": PACKED }),
  },
  { name: "detached", files: head(`${A}\n`) },
  { name: "detached-hex", files: head(`${HEX}\n`) },
  { name: "detached-sha256", files: head(`${LONG}\n`) },
  { name: "detached-uppercase", files: head(`${HEX.toUpperCase()}\n`) },
  { name: "unborn", files: head("ref: refs/heads/main\n") },
  { name: "ref-no-space", files: head("ref:refs/heads/main", { ".git/refs/heads/main": A }) },
  {
    name: "ref-crlf",
    files: head("ref: refs/heads/main \r\n", { ".git/refs/heads/main": `${A}\r\n` }),
  },
  { name: "ref-two-words", files: head("ref: refs/heads/a b\n", { ".git/refs/heads/a": A }) },
  { name: "head-garbage", files: head("hello\n") },
  { name: "head-empty", files: head("") },
  { name: "head-missing", files: { ".git/config": "" } },
  { name: "head-directory", files: { ".git/HEAD": null } },
  {
    name: "loose-ref-empty",
    files: head("ref: refs/heads/main\n", {
      ".git/refs/heads/main": "",
      ".git/packed-refs": PACKED,
    }),
  },
  {
    name: "loose-ref-garbage",
    files: head("ref: refs/heads/main\n", { ".git/refs/heads/main": "x" }),
  },
  {
    name: "loose-ref-directory",
    files: head("ref: refs/heads/main\n", {
      ".git/refs/heads/main": null,
      ".git/packed-refs": PACKED,
    }),
  },
  {
    name: "symbolic-chain-4",
    files: head("ref: r1", {
      ".git/r1": "ref: r2",
      ".git/r2": "ref: r3",
      ".git/r3": "ref: r4",
      ".git/r4": A,
    }),
  },
  {
    name: "symbolic-chain-5",
    files: head("ref: r1", {
      ".git/r1": "ref: r2",
      ".git/r2": "ref: r3",
      ".git/r3": "ref: r4",
      ".git/r4": "ref: r5",
      ".git/r5": A,
    }),
  },
  {
    name: "packed-crlf",
    files: head("ref: refs/heads/main", {
      ".git/packed-refs": `${B} refs/heads/main\r\n${C} refs/heads/x\r\n`,
    }),
  },
  {
    name: "packed-crlf-last-line",
    files: head("ref: refs/heads/main", {
      ".git/packed-refs": `${C} refs/heads/x\r\n${B} refs/heads/main\r\n`,
    }),
  },
  {
    name: "packed-extra-field",
    files: head("ref: refs/heads/main", { ".git/packed-refs": `${B} refs/heads/main x\n` }),
  },
  {
    name: "packed-bad-sha",
    files: head("ref: refs/heads/main", {
      ".git/packed-refs": `${B}0 refs/heads/main\n${C} refs/heads/main\n`,
    }),
  },
  { name: "no-git", files: { "README.md": "" } },
  { name: "git-file-no-gitdir", files: { ".git": "nothing\n" }, root: "." },
  {
    name: "linked-ref-in-common-dir",
    files: linked({
      ".git/worktrees/wt/HEAD": "ref: refs/heads/feature\n",
      ".git/refs/heads/feature": `${B}\n`,
    }),
    root: "wt",
  },
  {
    name: "linked-ref-in-git-dir-first",
    files: linked({
      ".git/worktrees/wt/HEAD": "ref: refs/bisect/bad\n",
      ".git/worktrees/wt/refs/bisect/bad": `${C}\n`,
      ".git/refs/bisect/bad": `${B}\n`,
    }),
    root: "wt",
  },
  {
    name: "linked-packed-in-common-dir",
    files: linked({
      ".git/worktrees/wt/HEAD": "ref: refs/heads/main\n",
      ".git/packed-refs": PACKED,
    }),
    root: "wt",
  },
  { name: "linked-detached", files: linked({ ".git/worktrees/wt/HEAD": `${C}\n` }), root: "wt" },
  {
    name: "linked-no-commondir",
    files: {
      "wt/.git": "gitdir: ../gd\n",
      "gd/HEAD": "ref: refs/heads/x\n",
      "gd/refs/heads/x": `${A}\n`,
    },
    root: "wt",
  },
  { name: "linked-gitdir-missing", files: { "wt/.git": "gitdir: ../nowhere\n" }, root: "wt" },
];

function written(files: Files): string {
  const dir = realpathSync(mkdtempSync(join(tmpdir(), "squeal-presence-git-")));
  for (const [path, text] of Object.entries(files)) {
    const full = join(dir, path);
    if (text === null) {
      mkdirSync(full, { recursive: true });
    } else {
      mkdirSync(dirname(full), { recursive: true });
      writeFileSync(full, text);
    }
  }
  return dir;
}

export function withGit<T>(files: Files, root: string, read: (root: AbsolutePath) => T): T {
  const dir = written(files);
  try {
    return read(join(dir, root) as AbsolutePath);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

/** The `gitHead` lines. */
export function gitHeadLines(): object[] {
  return GIT_CASES.map((c) => ({
    kind: "gitHead",
    name: c.name,
    input: { files: c.files, root: c.root ?? "." },
    output: withGit(c.files, c.root ?? ".", readGitHead),
  }));
}
