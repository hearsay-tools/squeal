import { hashInChild } from "../../src/core/ci/endpoints-child.js";
import type { AbsolutePath } from "../../src/core/types/common.js";

/*
 * Row 018-109 (review 0.1.803-r4 N6): `hashInChild` with a relaunch
 * executable that does not exist, in a process with no
 * `uncaughtException` handler, so a second error from the same child
 * would end it with code 1. It prints each rejection's code, waits for
 * any later error to arrive, and exits 0.
 */
const [missing = "", root = process.cwd()] = process.argv.slice(2);
const clock = { over: false, begin: () => {}, hashed: () => {} };
const stop = new AbortController();
const rejections: string[] = [];
hashInChild(
  [missing],
  { root: root as AbsolutePath, format: "sha1", commit: null },
  clock,
  stop.signal,
).then(
  () => rejections.push("resolved"),
  (error: NodeJS.ErrnoException) => rejections.push(error.code ?? error.message),
);
setTimeout(() => {
  process.stdout.write(`${JSON.stringify(rejections)}\n`);
}, 500);
