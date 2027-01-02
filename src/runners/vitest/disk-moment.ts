import { existsSync } from "node:fs";
import type { DevEnvironment } from "vite";
import type { AbsolutePath } from "../../core/types/common.js";

/** Goes up when a moment ends, for all walks. */
let moment = 0;
let ending = false;
/** Calls of plugin hooks that go on, and whether one began or ended since the last wait. */
let hooks = 0;
let stirred = false;
const seen = new WeakSet<object>();
const heard = new WeakSet<object>();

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
 * A plugin's hook can also run between two steps of a walk that waits for nothing: a
 * walk beside it asked Vite for a module, or both waited for the same one. Until the
 * hook is done each question goes to the disk (`reviews/row-1410.md`). A hook that
 * waits for something of its own goes on in another moment, so it costs nothing here.
 *
 * An answer kept for the whole walk was wrong (`reviews/row-1379b.md`): a file goes, a
 * module made meanwhile reads its twin in the public folder, and the file comes back.
 */
export function askedAtOnce(): (file: AbsolutePath) => boolean {
  const known = new Map<AbsolutePath, boolean>();
  let at = moment;
  return (file) => {
    if (stirred && hooks > 0) return existsSync(file);
    if (at !== moment) {
      known.clear();
      at = moment;
    }
    endSoon();
    let there = known.get(file);
    if (there === undefined) {
      there = existsSync(file);
      known.set(file, there);
    }
    return there;
  };
}

function endSoon(): void {
  if (ending) return;
  ending = true;
  process.nextTick(endMoment);
}

function endMoment(): void {
  ending = false;
  stirred = false;
  moment++;
}

/** Files can have moved just now, and can move until no hook goes on. */
function stir(): void {
  moment++;
  stirred = true;
  endSoon();
}

/** Told of each transform that a walk reads, before what it names is asked for. */
export function meetsTransform(transform: object): void {
  if (seen.has(transform)) return;
  seen.add(transform);
  stir();
}

/** Hears each call of the project's plugins. Before any other wrapper, so that only they count. */
export function hearHooks(container: DevEnvironment["pluginContainer"]): void {
  if (heard.has(container)) return;
  heard.add(container);
  for (const name of ["resolveId", "load", "transform", "watchChange"] as const) {
    const call = container[name].bind(container) as (...args: unknown[]) => Promise<unknown>;
    const counted = (...args: unknown[]) => {
      hooks++;
      stir();
      const done = () => {
        hooks--;
        stir();
      };
      const answer = call(...args);
      answer.then(done, done);
      return answer;
    };
    container[name] = counted as never;
  }
}
