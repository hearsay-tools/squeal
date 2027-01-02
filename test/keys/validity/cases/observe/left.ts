import type { Case } from "../../case.js";

/* A test that leaves a folder with a made-up name (032-1424). */

const files = {
  "scratch/.keep": "",
  "src/value.js": "module.exports = 1;\n",
  "test/left.test.js": "// the test file the script works for\n",
};
const make = [
  'const fs = require("node:fs");',
  'fs.statSync("src"); fs.statSync("none", { throwIfNoEntry: false });',
  'const temp = fs.mkdtempSync("scratch/t-");',
  'fs.writeFileSync(temp + "/f", "1");',
];

export const LEFT_FOLDERS: readonly Case[] = [
  {
    kind: "observe",
    name: "a folder from mkdtemp that stays, with copies and links in it",
    why: "032-1424: the recorder also tells whether a call of the run can show the next one the folder; the paths, listings and directories written are kept as before",
    input: {
      files,
      testFile: "test/left.test.js",
      script: [
        ...make,
        'const fd = fs.openSync(temp + "/f"); fs.fstatSync(fd); fs.closeSync(fd);',
        'fs.cpSync("src", temp + "/src", { recursive: true });',
        'fs.symlinkSync("f", temp + "/l"); fs.writeFileSync(temp + "/l", "2");',
        'fs.writeFileSync(temp + "/src/new", ""); fs.rmSync(temp + "/src", { recursive: true });',
        "fs.rmSync(temp, { recursive: true }); fs.mkdirSync(temp); fs.chmodSync(temp, 0o700);",
        'process.stdout.write(temp + "\\n");',
      ].join("\n"),
      temporary: true,
    },
  },
  {
    kind: "observe",
    name: "a folder from mkdtemp that stays, and a name in it that is too long",
    why: "032-1424: nobody can say where that name leads, which changes no path that is kept",
    input: {
      files,
      testFile: "test/left.test.js",
      script: [
        ...make,
        'fs.symlinkSync("f", temp + "/l");',
        'try { fs.writeFileSync(temp + "/" + "x".repeat(300), ""); } catch {}',
        'process.stdout.write(temp + "\\n");',
      ].join("\n"),
      temporary: true,
    },
  },
];
