import type { Case } from "../../case.js";

/*
 * Reads below directories the run made (016 D4, the written-directory
 * bound): `mkdir` of a directory that holds a fixture, and `mkdtemp` of one
 * a process out of the recorder's reach writes into. The core reads
 * `written` to drop a git-ignored path below one.
 */

export const OBSERVED_WRITTEN: readonly Case[] = [
  {
    kind: "observe",
    name: "an incomplete recording beside a fixed rewrite",
    why: "032-1136: a missing stream can veto only the new ownership evidence",
    input: {
      files: { "test/scratch.js": "" },
      testFile: "test/scratch.js",
      script: [
        'const fs = require("node:fs");',
        'fs.mkdirSync("cache/dir", { recursive: true });',
        'fs.writeFileSync("cache/dir/other", "mine");',
        'fs.writeFileSync("cache/dir/other", "mine");',
        'fs.writeFileSync("cache/dir/out", "mine");',
        'fs.readFileSync("cache/dir/out", "utf8");',
        'require("node:child_process").execFileSync(process.execPath, ["-e", "0"]);',
        'fs.mkdirSync(JSON.parse(process.env.SQUEAL_OBSERVE).out + "/partial.ndjson");',
      ].join("\n"),
    },
  },
  {
    kind: "observe",
    name: "a read of the run's bytes below mkdtemp and a second observation",
    why: "032-1136: the same inputs and rewrites; evidence about their origin applies to the just-completed run alone",
    input: {
      files: { "scratch/nested/old": "marker", "test/scratch.js": "" },
      testFile: "test/scratch.js",
      script: [
        'const fs = require("node:fs");',
        'const d = fs.mkdtempSync("scratch/nested/run-");',
        'for (const name of ["single", "again"]) {',
        '  const path = d + "/" + name;',
        '  fs.writeFileSync(path, "mine");',
        '  fs.readFileSync(path, "utf8");',
        '  if (name === "single") fs.statSync(path);',
        "}",
        "fs.rmSync(d, { recursive: true });",
        'fs.existsSync(d + "/again");',
        'const direct = fs.mkdtempSync("scratch/nested/yes-");',
        'fs.writeFileSync(direct + "/out", "mine");',
        'fs.readFileSync(direct + "/out", "utf8");',
        "fs.rmSync(direct, { recursive: true });",
        'process.stdout.write(direct + "\\n");',
        'process.stdout.write(d + "\\n");',
      ].join("\n"),
      temporary: true,
    },
  },
  {
    kind: "observe",
    name: "reads below a directory made by mkdir and one made by mkdtemp",
    why: "016 D4, the case that stands for RECORDER_VERSION 4: the recorder records mkdtemp as a create, and observedInputs names the directories the run wrote, created or removed above a kept path as `written`, which the core's written-directory bound reads, so what is kept changes (the human, 2026-10-25)",
    input: {
      files: {
        "out/data.txt": "1\n",
        "scratch/.keep": "",
        "src/value.txt": "2\n",
        "test/written.test.js": "// the test file the script works for\n",
      },
      testFile: "test/written.test.js",
      script: [
        'const fs = require("node:fs");',
        'const { execFileSync } = require("node:child_process");',
        'fs.mkdirSync("out", { recursive: true });',
        'fs.readFileSync("out/data.txt");',
        'const temp = fs.mkdtempSync("scratch/t-");',
        'execFileSync("cp", ["src/value.txt", temp + "/value.txt"]);',
        'fs.readFileSync(temp + "/value.txt");',
        'process.stdout.write(temp + "\\n");',
      ].join("\n"),
      temporary: true,
    },
  },
  {
    kind: "observe",
    name: "a file handle and a directory a promise gives",
    why: "032-590: the caller gets the promise after the recorder's look at `promises.open` and `promises.mkdtemp`; the path a handle reads or writes and the directory made are kept as before",
    input: {
      files: {
        "in.txt": "1\n",
        "log.txt": "2\n",
        "scratch/.keep": "",
        "src/value.txt": "3\n",
        "test/written.test.js": "// the test file the script works for\n",
      },
      testFile: "test/written.test.js",
      script: [
        'const { promises } = require("node:fs");',
        'const { execFileSync } = require("node:child_process");',
        "(async () => {",
        '  const read = await promises.open("in.txt");',
        "  await read.readFile();",
        "  await read.close();",
        '  const log = await promises.open("log.txt", "r+");',
        '  await log.write("x");',
        "  await log.close();",
        '  const temp = await promises.mkdtemp("scratch/t-");',
        '  execFileSync("cp", ["src/value.txt", temp + "/value.txt"]);',
        '  await promises.readFile(temp + "/value.txt");',
        '  process.stdout.write(temp + "\\n");',
        "})();",
      ].join("\n"),
      temporary: true,
    },
  },
  {
    kind: "observe",
    name: "a directory that mkdtemp gives a callback, and questions for .git",
    why: "032-784 and 032-787: the recorder also tells which directories mkdtemp named and whether .git was asked for more than its kind; the paths, listings and directories written are kept as before",
    input: {
      files: {
        ".git/HEAD": "ref: refs/heads/main\n",
        "scratch/.keep": "",
        "src/value.txt": "3\n",
        "test/written.test.js": "// the test file the script works for\n",
      },
      testFile: "test/written.test.js",
      script: [
        'const fs = require("node:fs");',
        'const { execFileSync } = require("node:child_process");',
        'fs.accessSync(".git");',
        'fs.readFileSync(".git/HEAD");',
        'fs.mkdtemp("scratch/t-", (error, temp) => {',
        "  if (error) throw error;",
        '  execFileSync("cp", ["src/value.txt", temp + "/value.txt"]);',
        '  fs.readFileSync(temp + "/value.txt");',
        '  process.stdout.write(temp + "\\n");',
        "});",
      ].join("\n"),
      temporary: true,
    },
  },
  {
    kind: "observe",
    name: "a directory and a file with a name from crypto.randomUUID",
    why: "032-784: the recorder also tells which paths hold a value that this process got from randomUUID; the paths, listings and directories written are kept as before, also of a name that only looks random",
    input: {
      files: {
        "scratch/0123456789ab/value.txt": "3\n",
        "test/written.test.js": "// the test file the script works for\n",
      },
      testFile: "test/written.test.js",
      script: [
        'const fs = require("node:fs");',
        'const crypto = require("node:crypto");',
        'const temp = "scratch/t-" + crypto.randomUUID();',
        'fs.readFileSync("scratch/0123456789ab/value.txt");',
        "fs.mkdirSync(temp);",
        'fs.writeFileSync(temp + "/value.txt", "3");',
        'fs.readFileSync(temp + "/value.txt");',
        "fs.readdirSync(temp);",
        'process.stdout.write(temp + "\\n");',
      ].join("\n"),
      temporary: true,
    },
  },
];
