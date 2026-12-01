import type { Case } from "../../case.js";

/*
 * Row 011-484: a test that walks a Python subtree reads its virtualenv, its
 * bytecode and the caches `ruff` and `pytest` keep there. The candidate drops
 * them from what a run observed (`inputsOfReads`) and from what another
 * worktree stored, read back (`effectiveObserved`), and keeps a git-ignored
 * input that is none of them. A release before kept them in the closure, so
 * the keys differ.
 */

const TEST = "test/a.test.ts";

const INPUT = {
  files: {
    ".gitignore": ".venv/\n__pycache__/\n.ruff_cache/\n.pytest_cache/\n*.pyc\nignored/\n",
    "squeal.config.json": `${JSON.stringify({ observe: { runtimeInputs: true } })}\n`,
    "pkg/mod.py": "x = 1\n",
    [TEST]: "// a\n",
  },
  untracked: {
    ".venv/bin/python": "py\n",
    ".venv/lib/site.py": "site\n",
    "pkg/__pycache__/mod.cpython-314.pyc": "pyc\n",
    "pkg/.ruff_cache/CACHEDIR.TAG": "tag\n",
    ".pytest_cache/v/cache/nodeids": "[]\n",
    "pkg/a.pyc": "pyc\n",
    "ignored/data.txt": "data\n",
  },
  environment: {
    project: "",
    runnerName: "validity",
    runnerVersion: "1",
    adapterVersion: "1",
    resolvedConfig: "{}",
    files: [],
  },
  closures: [{ path: TEST, imports: [] }],
} as const;

export const TOOL_ARTIFACTS: readonly Case[] = [
  {
    kind: "assemble",
    name: "a run's virtualenv, bytecode and tool-cache reads, beside an ignored input",
    why: "011-484: the record drops virtualenv, bytecode and tool-cache files and listings from what a run observed (inputsOfReads), so they leave the closure; a release before keyed them, so the keys differ",
    input: {
      ...INPUT,
      runtime: {
        freshObserved: [
          {
            path: TEST,
            paths: [
              ".venv/bin/python",
              "pkg/__pycache__/mod.cpython-314.pyc",
              "pkg/.ruff_cache/CACHEDIR.TAG",
              ".pytest_cache/v/cache/nodeids",
              "pkg/a.pyc",
              "ignored/data.txt",
            ],
            directories: ["pkg/.ruff_cache", "pkg"],
          },
        ],
      },
    },
  },
  {
    kind: "assemble",
    name: "virtualenv and tool-cache paths another worktree stored, read back",
    why: "011-484: every read of the shared observed set leaves virtualenv and tool-cache paths out (effectiveObserved), so a store a release before filled sheds them from the closure; a release before keyed them, so the keys differ",
    input: {
      ...INPUT,
      elsewhere: {
        observed: [
          {
            path: TEST,
            paths: [
              ".venv/lib/site.py",
              ".venv/",
              "pkg/.ruff_cache/CACHEDIR.TAG",
              "pkg/.ruff_cache/",
              "ignored/data.txt",
              "pkg/mod.py",
            ],
          },
        ],
      },
    },
  },
  {
    kind: "assemble",
    name: "a restored saved combined closure that holds virtualenv and tool-cache artifacts (review 0.1.722 B1)",
    why: "011-484 (review 0.1.722 B1): setClosure(..., true) strips virtualenv and tool-cache paths from a persisted combined closure before keeping and assembly, so existing stores shed them on startup",
    input: {
      ...INPUT,
      runtime: {
        restored: [
          {
            path: TEST,
            imports: [
              ".venv/lib/site.py",
              "pkg/.ruff_cache/CACHEDIR.TAG",
              "pkg/.ruff_cache/",
              "ignored/data.txt",
              TEST,
            ],
          },
        ],
      },
    },
  },
];
