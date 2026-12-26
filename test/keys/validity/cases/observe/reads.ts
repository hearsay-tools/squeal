import type { Case } from "../../case.js";

/* The paths a run is observed to read, stat and list, kept for later keys (001-132, 001-134, 001-139). */

const files = {
  "data/config.json": "{}\n",
  "src/value.txt": "1\n",
  "fixtures/a.txt": "a\n",
  "fixtures/deep/b.txt": "b\n",
  "test/reads.test.js": "// the test file the script works for\n",
};

export const OBSERVED_READS: readonly Case[] = [
  {
    kind: "observe",
    name: "a stat, a read and a listing",
    why: "001-132, 001-134: a stat'ed and a read path, and a listed directory as its listing path",
    input: {
      files,
      testFile: "test/reads.test.js",
      script: [
        'const fs = require("node:fs");',
        'fs.statSync("data/config.json");',
        'fs.readFileSync("src/value.txt");',
        'fs.readdirSync("fixtures");',
      ].join("\n"),
    },
  },
  {
    kind: "observe",
    name: "a recursive listing",
    why: "001-139: a recursive listing is kept as a listing among `recursive` too",
    input: {
      files,
      testFile: "test/reads.test.js",
      script: 'require("node:fs").readdirSync("fixtures", { recursive: true });',
    },
  },
  {
    kind: "observe",
    name: "a listing of the worktree itself",
    why: "032-910: the worktree's root is a listing as any folder's is, so a file added there re-keys the test; before, nothing named it and the pass stayed",
    input: {
      files,
      testFile: "test/reads.test.js",
      script: 'require("node:fs").readdirSync(".");',
    },
  },
  {
    kind: "observe",
    name: "a read through a symlink",
    why: "011 C3, 025-04: reading a symlink inside the worktree keeps both the link path and its resolved target",
    input: {
      files,
      testFile: "test/reads.test.js",
      script: [
        'const fs = require("node:fs");',
        'const { execFileSync } = require("node:child_process");',
        'execFileSync("ln", ["-s", "src/value.txt", "link.txt"]);',
        'fs.readFileSync("link.txt", "utf8");',
      ].join("\n"),
    },
  },
];
