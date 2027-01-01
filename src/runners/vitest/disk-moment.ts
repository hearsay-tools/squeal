import { existsSync } from "node:fs";
import type { AbsolutePath } from "../../core/types/common.js";

/** Goes up when a moment ends, for all walks. */
let moment = 0;
let ending = false;
const seen = new WeakSet<object>();

/**
 * Whether files are there, for one walk. Each import of each module asks, and most
 * name the same files: 3.9 million questions of 2,636 walks (row 032-1410).
 *
 * An answer counts for one moment only. A moment is over when all work that was
 * ready is done, so before this process hears of anything else: a file read, a
 * timer, a message (`nextTick` runs after the last microtask). It is also over when
 * a walk meets a transform for the first time, since a plugin can have moved files
 * while it was made. So a module never gets an answer older than its own transform,
 * and each answer is one that the disk could have given without the memory.
 *
 * An answer kept for the whole walk was wrong (`reviews/row-1379b.md`): a file goes, a
 * module made meanwhile reads its twin in the public folder, and the file comes back.
 */
export function askedAtOnce(): (file: AbsolutePath) => boolean {
  const known = new Map<AbsolutePath, boolean>();
  let at = moment;
  return (file) => {
    if (at !== moment) {
      known.clear();
      at = moment;
    }
    if (!ending) {
      ending = true;
      process.nextTick(endMoment);
    }
    let there = known.get(file);
    if (there === undefined) {
      there = existsSync(file);
      known.set(file, there);
    }
    return there;
  };
}

function endMoment(): void {
  ending = false;
  moment++;
}

/** Told of each transform that a walk reads, before what it names is asked for. */
export function meetsTransform(transform: object): void {
  if (seen.has(transform)) return;
  seen.add(transform);
  moment++;
}
