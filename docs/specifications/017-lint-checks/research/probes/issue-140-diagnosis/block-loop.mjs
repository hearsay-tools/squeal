// Throwaway probe (row 017-41, W1). The product's `runInGroup` (src, unchanged)
// runs one oxlint child with the 5 s guard while this process blocks its own
// main thread, as a long synchronous store write does in the daemon. The child
// is wrapped in /usr/bin/time, so its own elapsed time is printed beside the
// guard's verdict. Makes no CPU load: the block is Atomics.wait (asleep).
//
// usage: node block-loop.mjs <project-root> <blockStartMs> <blockMs> [files]
import { execFileSync } from "node:child_process";
import { realpathSync } from "node:fs";
import { loadavg } from "node:os";
import { join, resolve } from "node:path";

const here = import.meta.dirname;
const repo = resolve(here, "../../../../../..");
const { runInGroup } = await import(join(repo, "src/core/lint/provider/oxlint/spawn.ts"));
const [rootArg, startArg, blockArg, filesArg] = process.argv.slice(2);
const root = resolve(rootArg);
const blockStart = Number(startArg);
const blockMs = Number(blockArg);
const n = Number(filesArg ?? 1);
const bin = join(realpathSync(join(root, "node_modules/oxlint")), "bin/oxlint");
const files = execFileSync("git", ["ls-files", "packages/cezar/src/core/*.ts"], { cwd: root, encoding: "utf8" })
  .split("\n")
  .filter(Boolean)
  .slice(0, n);

const sleep = (ms) => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms);
const load1 = loadavg()[0];
const t0 = performance.now();
const pending = runInGroup(
  "/usr/bin/time",
  ["-f", "CHILD_ELAPSED %e s", process.execPath, bin, "--format", "json", "--threads", "1", "--", ...files],
  { cwd: root, env: process.env, guardMs: 5_000 },
);
if (blockMs > 0) {
  await new Promise((r) => setTimeout(r, blockStart));
  sleep(blockMs); // the main thread is unavailable, as in a long synchronous write
}
const run = await pending;
const settledMs = Math.round(performance.now() - t0);
let linted = null;
try {
  linted = JSON.parse(run.stdout).number_of_files;
} catch {}
console.log(
  JSON.stringify({
    load1,
    files: n,
    block: blockMs > 0 ? `${blockStart}..${blockStart + blockMs} ms` : "none",
    timedOut: run.timedOut,
    code: run.code,
    signal: run.signal,
    linted,
    childElapsed: (run.stderr.match(/CHILD_ELAPSED .*/) ?? [null])[0],
    settledMs,
  }),
);
