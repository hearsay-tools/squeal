import type { Case } from "../../case.js";

/*
 * What the recorder does with a promise of the test's (row 032-590): the
 * caller gets the promise after the recorder's look, where the last release
 * gave Node's own with a handler beside it. A failure the test handles, a
 * promise with no `then` and a look that throws keep what is recorded.
 *
 * No case here forgets to await a failure. That test fails now, as it does
 * without Squeal, and the last release stored a pass for it: the outputs
 * differ, on purpose. `test/runners/observe/forgotten-await.test.ts` has it.
 */

const files = {
  "in.txt": "1\n",
  "log.txt": "2\n",
  "test/promises.test.js": "// the test file the script works for\n",
};
const testFile = "test/promises.test.js";

export const OBSERVED_PROMISES: readonly Case[] = [
  {
    kind: "observe",
    name: "an open and a mkdtemp that fail, each failure handled",
    why: "032-590: the promise the caller gets fails as Node's own does, and a failed open keeps the path it asked for",
    input: {
      files,
      testFile,
      script: [
        'const { promises } = require("node:fs");',
        "(async () => {",
        '  const codes = [await promises.open("gone/in.txt").catch((e) => e.code)];',
        '  codes.push(await promises.mkdtemp("gone/t-").catch((e) => e.code));',
        '  if (codes.join() !== "ENOENT,ENOENT") throw new Error(codes.join());',
        "})();",
      ].join("\n"),
    },
  },
  {
    kind: "observe",
    name: "an open whose promise has no `then` when it is made",
    why: "032-590: what `open` gives is looked at only as a promise; without a `then` the caller gets it as it is, and the path is recorded as before",
    input: {
      files,
      testFile,
      script: [
        'const { promises } = require("node:fs");',
        "const { then } = Promise.prototype;",
        "delete Promise.prototype.then;",
        'const opened = promises.open("in.txt");',
        "Promise.prototype.then = then;",
        "opened.then((handle) => handle.close());",
      ].join("\n"),
    },
  },
  {
    kind: "observe",
    name: "an open of a handle whose methods cannot be replaced",
    why: "032-590: the recorder's look at the handle throws and the caller gets its handle all the same; the paths opened are recorded as before",
    input: {
      files,
      testFile,
      script: [
        'const { promises } = require("node:fs");',
        "// The last release's look threw beside the test's promise, unhandled.",
        'process.on("unhandledRejection", () => {});',
        "(async () => {",
        "  const outside = await promises.open(process.execPath);",
        "  Object.freeze(Object.getPrototypeOf(outside));",
        "  await outside.close();",
        '  const log = await promises.open("log.txt", "r+");',
        '  await log.write("x");',
        "  await log.close();",
        "})();",
      ].join("\n"),
    },
  },
];
