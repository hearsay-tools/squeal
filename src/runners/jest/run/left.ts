import { readdirSync, readFileSync } from "node:fs";
import { CHILD_VARIABLE } from "../../../core/daemon/escaped.js";
import { statOf } from "../../../core/daemon/terminate.js";

/*
 * Row 032-990: the end of a run ends every process with the run's mark. One
 * can be a service that a transformer started and holds in the warm worker
 * (esbuild's): the worker's next batch would find it gone, so `warm.ts` keeps
 * no worker whose batch left a process. Found through `/proc`: elsewhere no
 * process counts, and none is ended there either.
 */

/** The pids of this moment. */
export function processes(): Set<string> {
  try {
    return new Set(readdirSync("/proc").filter((name) => /^\d+$/.test(name)));
  } catch {
    return new Set();
  }
}

/**
 * Whether a process that is not in `earlier` was started with the mark in
 * `env`, a batch's. The worker's own mark is set later, so it does not show.
 * `others` are the pids of the other workers: they can run batches of the
 * same run, and what is below one of them is for that one to judge.
 */
export function leftSome(
  env: Readonly<Record<string, string | undefined>>,
  earlier: ReadonlySet<string>,
  others: ReadonlySet<number>,
): boolean {
  const mark = env[CHILD_VARIABLE];
  if (mark === undefined || mark === "") return false;
  const entry = `\0${CHILD_VARIABLE}=${mark}\0`;
  for (const pid of processes()) {
    if (earlier.has(pid)) continue;
    try {
      if (!`\0${readFileSync(`/proc/${pid}/environ`, "latin1")}`.includes(entry)) continue;
    } catch {
      continue; // gone, or another user's
    }
    if (statOf(Number(pid)) !== null && !isBelow(Number(pid), others)) return true;
  }
  return false;
}

/** Whether `pid` is in the group of one of `workers`, or one started it. */
function isBelow(pid: number, workers: ReadonlySet<number>): boolean {
  for (let at = statOf(pid); at !== null; at = statOf(at.ppid)) {
    if (workers.has(at.pgrp) || workers.has(at.ppid)) return true;
    if (at.ppid <= 1) return false;
  }
  return false;
}
