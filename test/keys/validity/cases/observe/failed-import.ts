import type { Case } from "../../case.js";

/* A failed import of a missing script records the exact path it names; a bare one records nothing (011-60). */

export const FAILED_IMPORTS: readonly Case[] = [
  {
    kind: "observe",
    name: "a failed file:, relative, bare and entry-point import",
    why: "011-60 (gh-56): the absent target of a failed file: or relative import enters the observed set",
    input: {
      files: {
        "scripts/present.mjs": "export {};\n",
        "scripts/pre.cjs": "",
        "test/imports.test.js": "// the test file the script works for\n",
      },
      testFile: "test/imports.test.js",
      script: [
        'const { spawnSync } = require("node:child_process");',
        'const { pathToFileURL } = require("node:url");',
        'const esm = (code) => spawnSync(process.execPath, ["--input-type=module", "--eval", code]);',
        'esm("import \'" + pathToFileURL("scripts/missing.mjs").href + "?v=1\';");',
        "esm(\"import './scripts/relative.mjs';\");",
        "esm(\"import 'missing-package';\");",
        "esm(\"import 'file://host:port/bad.mjs';\");",
        "esm(\"import './scripts/present.mjs';\");",
        // a missing entry under a `--require` recorder resolves with no parent URL
        'spawnSync(process.execPath, ["--require", "./scripts/pre.cjs", "scripts/entry.cjs"]);',
        'try { require("./scripts/required.cjs"); } catch {}',
      ].join("\n"),
    },
  },
  {
    kind: "observe",
    name: "a required folder, its package.json there or not",
    why: "032-886: which file a folder loads is for its package.json to say, and Node reads it without an fs call",
    input: {
      files: {
        "src/box/index.js": "",
        "src/full/package.json": '{"main":"entry.js"}\n',
        "src/full/entry.js": "",
        "src/file.js": "",
        "test/folder.test.js": "// the test file the script works for\n",
      },
      testFile: "test/folder.test.js",
      script: 'for (const name of ["box", "full", "file"]) require("./src/" + name);',
    },
  },
  {
    kind: "observe",
    name: "a required folder beside a link that nobody can follow",
    why: "032-886: Node skips the link; its name and the names after it are reads",
    input: {
      files: {
        "src/box/index.js": "",
        "test/folder.test.js": "// the test file the script works for\n",
      },
      testFile: "test/folder.test.js",
      script: 'require("node:fs").symlinkSync("box.js", "src/box.js"); require("./src/box");',
    },
  },
  {
    kind: "observe",
    name: "a required folder that mkdtemp made",
    why: "032-886: the recorder also tells which names of a load were missing and which are random; the paths, listings and directories written are kept as before",
    input: {
      files: {
        "scratch/.keep": "",
        "src/value.js": "module.exports = 1;\n",
        "test/folder.test.js": "// the test file the script works for\n",
      },
      testFile: "test/folder.test.js",
      script: [
        'const { execFileSync } = require("node:child_process");',
        'const temp = require("node:fs").mkdtempSync("scratch/t-");',
        'execFileSync("cp", ["src/value.js", temp + "/index.js"]);',
        'require("./" + temp);',
        'process.stdout.write(temp + "\\n");',
      ].join("\n"),
      temporary: true,
    },
  },
];
