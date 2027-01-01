import type { ChildProcess } from "node:child_process";
import type { AbsolutePath } from "../../core/types/common.js";
import { statOf } from "./config-looks.js";

/*
 * Row 032-1360: the processes that a configuration starts as it is loaded. Its
 * load lasts until they have ended: what one of them wrote is the
 * configuration's work, and an edit that lands there by chance is not so often.
 */

interface Life {
  readonly start: number;
  /** Infinity while it runs. */
  end: number;
}

/** A file's time can be one tick of the system's clock behind. */
const TICK_MS = 10;

export class ConfigChildren {
  #lives: Life[] = [];
  readonly #open = new Map<ChildProcess, () => void>();

  clear(): void {
    this.#lives = [];
    this.#open.clear();
  }

  /** One that somebody waits for in place. Returns what ends it. */
  begins(): () => void {
    const life = { start: Date.now() - TICK_MS, end: Number.POSITIVE_INFINITY };
    this.#lives.push(life);
    return () => {
      life.end = Date.now();
    };
  }

  /** One that is about to start, and runs beside. */
  follow(child: ChildProcess): void {
    const ends = this.begins();
    this.#open.set(child, ends);
    child.once("exit", () => {
      ends();
      this.#open.delete(child);
    });
  }

  /** When all have ended, or after `ms`: a server or a watcher goes on. */
  async ended(ms: number): Promise<void> {
    // One that could not start has no end.
    const open = [...this.#open.keys()].filter((child) => child.pid !== undefined);
    if (open.length === 0) return;
    let timer: NodeJS.Timeout | undefined;
    await Promise.race([
      Promise.all(open.map((child) => new Promise((resolve) => child.once("exit", resolve)))),
      new Promise((resolve) => {
        timer = setTimeout(resolve, ms);
      }),
    ]);
    clearTimeout(timer);
  }

  /** Whether `file` as it is now was written while one of them ran. */
  wrote(file: AbsolutePath): boolean {
    const at = statOf(file)?.ctimeMs;
    return at !== undefined && this.#lives.some((life) => life.start <= at && at <= life.end);
  }
}
