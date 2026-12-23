// The one exception in the used-store cells' proof (README, "Lost coverage records"). The TS
// daemon deletes a Vitest host's coverage folder 60 s after its last test, also when its mapper
// has not read every payload in it (src/runners/vitest/coverage.ts, InstanceCoverage.remove).
// After the broad edit reruns 2,550 files in two worktrees, the mapper is minutes behind and
// those records never come. The TS leg may miss exactly the records its own daemon logged as
// lost that way since the broad edit; a Rust leg may miss none. Remove this file when the TS
// plugin keeps the payloads.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { idOf } from "./evidence.mjs";
import { sleep } from "./lib.mjs";
import { verified } from "./paired-start.mjs";

/** Starts the reason of a leg whose wait ended before its coverage records settled. */
export const UNSETTLED = "coverage records not settled";

const LOST =
  /^(\S+) \[\d+\] squeal daemon: coverage: (\S+): Error: Error: ENOENT: no such file or directory, open '[^']*\/coverage-[^/']+\/\.tmp\/coverage-[^/']+\.json'/gm;

/** The test files a daemon's log names, from `since` on, as lost with their deleted payload. */
export function lostSince(log, since) {
  const paths = new Set();
  for (const [, at, path] of log.matchAll(LOST)) if (Date.parse(at) >= since) paths.add(path);
  return [...paths].sort();
}

/** When the scripted broad edit was made: its row is written when its result came. */
export function broadEditAt(session) {
  const rows = session.trim().split("\n");
  const row = rows.map((line) => JSON.parse(line)).findLast((r) => r.type === "broad");
  if (!row) throw Error("no broad edit in the session");
  return row.t - row.verdictMs;
}

/**
 * Waits for the proof after the sessions. The TS leg is asked first without the exception,
 * then with the files its daemons named (`evidence` wants exactly those to be missing); while
 * the mapper still works, a missing record is not named yet and neither passes.
 */
export async function finalProof(ctx, revisions, limitMs, prove = verified, wait = sleep) {
  const { cell, roots, dir, o, now } = ctx;
  const deadline = now() + limitMs;
  for (;;) {
    try {
      return prove(ctx, revisions, false);
    } catch (error) {
      if (cell.backend === "ts") {
        const lost = {};
        for (const [i, root] of roots.entries()) {
          const session = readFileSync(join(o.out, `session-wt${i}.jsonl`), "utf8");
          const log = readFileSync(join(dir, "logs", `daemon-${idOf(root)}.log`), "utf8");
          lost[idOf(root)] = lostSince(log, broadEditAt(session));
        }
        cell.lostCoverage = lost;
        try {
          return prove(ctx, revisions, false);
        } catch {
          delete cell.lostCoverage;
        }
      }
      if (now() >= deadline) {
        // Neither lost nor there: the wait ended first, and nothing is claimed about them.
        if (!/missing coverage/.test(error.message)) throw error;
        throw Error(`${UNSETTLED} in ${limitMs / 1000} s: ${error.message}`);
      }
    }
    // Each try reads every record of both worktrees, on the CPU the mapper needs.
    await wait(15_000);
  }
}
