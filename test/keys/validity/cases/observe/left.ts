import type { Case } from "../../case.js";

/* A test that leaves a folder with a made-up name (032-1424). */

const files = {
  "scratch/.keep": "",
  "src/value.js": "module.exports = 1;\n",
  "test/left.test.js": "// the test file the script works for\n",
};
const make = [
  'const fs = require("node:fs");',
  'fs.readdirSync("src"); try { fs.readdirSync("none"); } catch {}',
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
        'fs.cpSync("src/value.js", temp + "/v.js", { recursive: true });',
        'fs.symlinkSync("f", temp + "/l"); fs.writeFileSync(temp + "/l", "2");',
        // Not by `rm`: what Node itself asks of a folder that goes is another row (032-1380).
        'for (const name of ["v.js", "l", "f"]) fs.unlinkSync(temp + "/" + name);',
        "fs.rmdirSync(temp); fs.mkdirSync(temp); fs.chmodSync(temp, 0o700);",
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
  {
    kind: "observe",
    name: "a folder from mkdtemp that stays, beside copies of a folder and of nothing",
    why: "032-1424, stands for a raise of RECORDER_VERSION: Node asks for what a copied folder brings below `fs`, so the recorder lists it itself: each folder is listed and each file read, and the pass goes when one changes",
    input: {
      files,
      testFile: "test/left.test.js",
      script: [
        ...make,
        'try { fs.cpSync("none", temp + "/n"); } catch {}',
        'fs.cpSync("src", temp + "/s", { recursive: true });',
        // What it made itself, a circle of links that the copy follows, and a folder that none can list.
        'fs.mkdirSync("made"); fs.writeFileSync("made/f", "1"); fs.symlinkSync("..", "made/up");',
        'fs.cpSync("made", temp + "/m", { recursive: true });',
        "const all = { recursive: true, dereference: true };",
        'fs.mkdirSync("made/in"); fs.symlinkSync("..", "made/in/up"); try { fs.cpSync("made/in", "made/in/i", all); } catch {}',
        'process.stdout.write(temp + "\\n"); fs.chmodSync("made", 0o300);',
        // Not `cpSync`, which ends the process of Node 22 there.
        'fs.cp("made", temp + "/o", all, () => { fs.chmodSync("made", 0o700); fs.rmSync("made", { recursive: true }); });',
      ].join("\n"),
      temporary: true,
    },
  },
  {
    kind: "observe",
    name: "new folders with the time of the run in their names",
    why: "032-1424: the recorder also tells that no later run asks for such a name; the paths, listings and directories written are kept as before",
    input: {
      files,
      testFile: "test/left.test.js",
      script: [
        'const fs = require("node:fs"); const now = Date.now();',
        "const dirs = [`scratch/run-${now}`, `scratch/p-${process.pid}-${now}`, `scratch/new/${now}`];",
        // The name that is too long comes before the call that ends the judgement.
        'fs.mkdirSync(dirs[0]); try { fs.mkdirSync(dirs[0] + "/1700000000000" + "x".repeat(300)); } catch {}',
        'for (const dir of dirs) { fs.mkdirSync(dir, { recursive: true }); fs.writeFileSync(dir + "/f", "1"); fs.readFileSync(dir + "/f"); }',
        'fs.mkdirSync("scratch/1700000000000");',
        'process.stdout.write(dirs.join("\\n") + "\\n");',
      ].join("\n"),
      temporary: true,
    },
  },
];
