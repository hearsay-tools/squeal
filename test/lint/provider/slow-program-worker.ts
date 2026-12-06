import fs from "node:fs";

/*
 * The ESLint worker on a host where building TypeScript's program is slow
 * (row 017-18): each read of TypeScript's `lib.es5.d.ts`, which every
 * program build makes, sleeps first. It sleeps, so it makes no CPU load.
 * Each such read also appends a line to the file `SLOW_PROGRAM_BUILDS`
 * names, so a test counts builds instead of timing them (row 011-437).
 * Set before the worker's observer, which wraps it and so still names the
 * code that reads.
 */

/**
 * Longer than the 1 s guard in `program-build.test.ts`; importing this entry would run it.
 * `SLOW_PROGRAM_MS` sets it for a test whose start budget must be longer than the guard.
 */
const SLOW_PROGRAM_MS = Number(process.env.SLOW_PROGRAM_MS ?? 2_000);

const { readFileSync, appendFileSync } = fs;
const builds = process.env.SLOW_PROGRAM_BUILDS;
const sleep = new Int32Array(new SharedArrayBuffer(4));
fs.readFileSync = function (this: unknown, ...args: unknown[]) {
  if (String(args[0]).endsWith("/lib.es5.d.ts")) {
    if (builds !== undefined) appendFileSync(builds, "build\n");
    Atomics.wait(sleep, 0, 0, SLOW_PROGRAM_MS);
  }
  return Reflect.apply(readFileSync, this, args);
} as typeof fs.readFileSync;
await import("../../../src/core/lint/provider/worker.js");
