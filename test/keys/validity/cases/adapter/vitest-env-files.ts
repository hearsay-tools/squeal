import type { TestFileRef } from "../../../../../src/core/types/keys.js";
import type { Case, VitestInput } from "../../case.js";

/*
 * Row 032-1096: the env files that Vite loads are files of the environment.
 * Only those that are there: a project without any keeps what it had.
 */
const TEST: TestFileRef = { project: "", path: "value.test.ts" };
const input = (files: Readonly<Record<string, string>>): VitestInput => ({
  files: {
    "package.json": '{ "name": "validity-env", "private": true, "type": "module" }\n',
    "vitest.config.ts": 'export default { test: { include: ["*.test.ts"] } };\n',
    [TEST.path]: `import { expect, it } from "vitest";
it("has the word", () => expect(import.meta.env.VITE_WORD ?? "none").toBeTruthy());
`,
    ...files,
  },
  closures: [TEST],
  environment: true,
  runs: [{ files: [TEST], touched: [], unwaited: true }],
});

export const VITEST_ENV_FILES: readonly Case[] = [
  {
    kind: "adapter:vitest",
    name: "a hosted project with an unreadable production file (032-1096)",
    why: "The inactive file cannot prevent a run. Only the settings the host loaded and nobody read separately can stand through a write.",
    input: {
      ...input({
        ".env.production.local": "OTHER=1\n",
        ".env": "VITE_WORD=one\n",
        ".env.test": "TEST=1\n",
        ".env.test.local": "OPT=local\n",
        "vitest.config.ts": `import {join} from "node:path";
export default {
  plugins: [{name:"declare-env",configResolved(config) {
    config.configFileDependencies.push(join(config.root, ".env.test.local"));
  }}],
  test:{include:["*.test.ts"],globalSetup:"./setup.ts"}
};`,
        "setup.ts": `import {existsSync,writeFileSync} from "node:fs";
export default function() { existsSync(".env.local"); writeFileSync(".env", "VITE_WORD=one\\n"); }`,
        [TEST.path]: `import { expect, it } from "vitest";
import text from "./.env.test?raw";
it("loads the setting and the file", () => expect(text).toContain("TEST=1"));`,
      }),
      hostWithDeniedEnv: ".env.production.local",
      observe: true,
    },
  },
  {
    kind: "adapter:vitest",
    name: "a hosted project whose configuration and global setup read files (row 032-1360)",
    why: "032-1360: Vitest loads both once, and the last release named nothing that they read: an old pass stood after an edit. Each file is an input now, a name that is not there one too, and a folder by its names",
    input: {
      ...input({
        // Nobody reads it. It makes the case one of a runner host.
        ".env.production.local": "OTHER=1\n",
        "vitest.config.ts": `import fs from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import linked from "linked";
import { READ } from "a-plugin";
const at = (path: string) => join(import.meta.dirname, path);
const load = createRequire(import.meta.url);
load("./config/one.cjs");
await import(at("link.mjs"));
try { load("./config/none.cjs"); } catch {}
fs.writeFileSync(at("data/made.txt"), "x");
fs.readFileSync(at("data/made.txt"));
fs.existsSync(at("data/none.txt"));
fs.existsSync(at("packages"));
try { fs.symlinkSync("loop", at("loop")); } catch {}
fs.existsSync(at("loop/below"));
fs.readdirSync(at("data"));
fs.readdirSync(at("config"), { recursive: true });
fs.readFile(at("data/later.txt"), () => fs.existsSync(at("data/later-none.txt")));
process.loadEnvFile(at("data/own.env"));
try { process.loadEnvFile(new URL("https://example.com")); } catch {}
// Modules that it does not load itself, one of a Squeal around it, and a copy with no such map.
await import(\`data:text/javascript,import "\${new URL("./config/foreign.mjs", import.meta.url)}"\`);
load("./config/observe/recorder.cjs")(() => fs.readFileSync(at("data/later.txt")));
await fs.promises.writeFile(at("data/a.timestamp-1-a.mjs"), "\\n//# sourceMappingURL=data:application/json;base64,eA==");
export default { plugins: [READ(at)], test: { projects: ["one", "two"].map((name) => ({
  extends: \`./\${name}.config.ts\`, test: { name, include: ["*.test.ts"] } })) } };
`,
        "one.config.ts": `import fs from "node:fs";
import { join } from "node:path";
fs.readFileSync(join(import.meta.dirname, "data/word.txt"));
export default { test: { globalSetup: "./setup.ts" } };
`,
        "two.config.ts": "export default {};\n",
        "config/foreign.mjs": "export {};\n",
        "config/observe/recorder.cjs":
          'require("node:fs").readFileSync(__filename);\nmodule.exports = (call) => call();\n',
        "config/one.cjs": 'require("./two.cjs");\n',
        "config/two.cjs":
          'require("./one.cjs");\nrequire("node:fs").readFileSync(require("node:path").join(__dirname, "../link.mjs"));\n',
        "packages/linked/package.json": '{"name":"linked","type":"module","exports":"./index.js"}',
        "packages/linked/index.js":
          'import fs from "node:fs";\nexport default fs.readFileSync(new URL("../../data/word.txt", import.meta.url), "utf8");\n',
        "node_modules/a-plugin/package.json":
          '{"name":"a-plugin","type":"module","exports":"./i.js"}',
        "node_modules/a-plugin/i.js": `import fs from "node:fs";
export const READ = (at) => ({ name: "a", configResolved() {
  fs.readdirSync(at("data")); fs.existsSync(at("data/word.txt")); fs.readFileSync(at("data/style.css"));
} });
`,
        "data/word.txt": "one",
        "data/real.txt": "one",
        "data/later.txt": "one",
        "data/own.env": "VALIDITY_OWN=1\n",
        "data/style.css": "",
        "setup.ts": `import fs from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
const load = createRequire(import.meta.url);
export default function () {
  load("./config/setup.cjs");
  fs.readFileSync(join(import.meta.dirname, "data/style.css"));
  fs.existsSync(join(import.meta.dirname, "data/none.txt"));
  fs.writeFileSync(join(import.meta.dirname, "data/made.txt"), "x");
}`,
        "config/setup.cjs":
          'require("node:fs").readFileSync(require("node:path").join(__dirname, "../data/real.txt"));\n',
      }),
      linkedOutside: { "value.mjs": "export const value = 1;\n" },
      closures: [{ ...TEST, project: "one" }],
      runs: [
        {
          files: ["one", "two"].map((project) => ({ ...TEST, project })),
          touched: [],
          unwaited: true,
        },
        // No setup runs again.
        {
          files: ["one", "two"].map((project) => ({ ...TEST, project })),
          touched: [],
          unwaited: true,
        },
      ],
      hostWithDeniedEnv: ".env.production.local",
      observe: true,
    },
  },
  {
    kind: "adapter:vitest",
    name: "two hosted projects that each make the file that they read (row 032-1360)",
    why: "032-1360: each load of the two moves what the first one read, so no process would find it as it was; in the second process the key says what each read found, and an edit of the configuration asks for it anew",
    input: {
      ...input({
        ".env.production.local": "OTHER=1\n",
        "vitest.config.ts": `import fs from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
try { fs.readFileSync(join(import.meta.dirname, ".env.production.local")); } catch {}
createRequire(import.meta.url)("./config/kept.cjs");
export default { test: { projects: ["./vitest.one.config.ts", "./vitest.two.config.ts"] } };
`,
        "config/kept.cjs":
          'require("node:fs").readFileSync(require("node:path").join(__dirname, "../data/word.txt"));\n',
        "data/word.txt": "one",
        ...Object.fromEntries(
          ["one", "two"].map((name) => [
            `vitest.${name}.config.ts`,
            `import { execFileSync } from "node:child_process";
import fs from "node:fs";
import { join } from "node:path";
const made = join(import.meta.dirname, "data/made.txt");
const late = join(import.meta.dirname, "data/late.txt");
fs.existsSync(late);
const write = "const [, file, text] = process.argv; require('fs').writeFileSync(file, text)";
for (const file of [made, late]) execFileSync(process.execPath, ["-e", write, file, "${name}"]);
fs.readFileSync(made);
export default { test: { name: "${name}", include: ["*.test.ts"] } };
`,
          ]),
        ),
      }),
      closures: [{ ...TEST, project: "one" }],
      closuresAfter: {
        edits: [{ path: "vitest.config.ts", text: "export default {};\n" }],
        closures: [{ ...TEST, project: "" }],
      },
      runs: [],
      hostWithDeniedEnv: ".env.production.local",
      hostsBefore: 1,
      observe: true,
    },
  },
  {
    kind: "adapter:vitest",
    name: "a hosted configuration that reads a file and then makes it anew (row 032-1360)",
    why: "032-1360: no load of it finds what it read, so after three in a row the file is its product: no input, as in the last release, and a note says so",
    input: {
      ...input({
        ".env.production.local": "OTHER=1\n",
        "vitest.config.ts": `import { execFileSync, spawn } from "node:child_process";
import fs from "node:fs";
import { join } from "node:path";
const at = (name) => join(import.meta.dirname, "data", name);
for (const name of ["made.txt", "link.txt", "late.txt"]) fs.existsSync(at(name));
try { fs.readFileSync(at("link.txt")); } catch {}
try { fs.readdirSync(at("all")); } catch {}
const code = \`const fs = require("fs"); const t = String(process.hrtime.bigint());
fs.mkdirSync("data/all", { recursive: true });
fs.writeFileSync("data/all/" + t, ""); fs.writeFileSync("data/real.txt", t);
try { fs.symlinkSync("real.txt", "data/link.txt"); } catch {}\`;
execFileSync(process.execPath, ["-e", code], { cwd: import.meta.dirname });
// The last one outlives the driver: its coverage would come into the folder while that is removed.
const env = { ...process.env, NODE_V8_COVERAGE: "" };
const run = { cwd: import.meta.dirname, env, stdio: "ignore" };
spawn(process.execPath, ["-e", "setTimeout(() => {}, 200)"], run).unref();
spawn(process.execPath, ["-e", "setTimeout(() => {}, 6000)"], run).unref();
export default { test: { include: ["*.test.ts"] } };
`,
        "data/keep": "",
      }),
      hostsBefore: 3,
      hostWithDeniedEnv: ".env.production.local",
      observe: true,
    },
  },
  {
    kind: "adapter:vitest",
    name: "a project without env files (row 032-1096)",
    why: "032-1096: the env files that could be there are named beside the environment and in no hash, so the key stays",
    input: input({}),
  },
  {
    kind: "adapter:vitest",
    name: "a project with env files (row 032-1096)",
    why: "032-1096: the last release did not name them, and an old pass stood after an edit of one; now each that is there is a file of the environment, so such a project runs once more",
    input: input({ ".env": "VITE_WORD=one\n", ".env.test.local": "VITE_WORD=two\n" }),
  },
  {
    kind: "adapter:vitest",
    name: "a configuration that sets variables, and an env file that comes (row 032-1096)",
    why: "032-1096: what an instance puts into the environment of its process is taken back before the next one, a new variable and one that was there; the files run as before",
    input: {
      ...input({
        "vitest.config.ts": `process.env.VALIDITY_NEW = "1";
process.env.PATH = \`\${process.env.PATH}:/validity\`;
export default { test: { include: ["*.test.ts"] } };
`,
      }),
      closuresAfter: { edits: [{ path: ".env", text: "VITE_WORD=one\n" }], closures: [TEST] },
    },
  },
];
