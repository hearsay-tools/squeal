import type { GateRun } from "./collect.js";
import type { KeeperDecisions, KeepOptions } from "./keep-pass.js";

/*
 * Row 011-440: when the gate does not read the stores, for a runner or for
 * all of them, each file a run of that runner completes is not kept, and
 * the reason reaches the caller as a keeper's own reason does: in
 * `notKept` and in `decided`. So `squeal proof` names it in `notStored`,
 * never "the gate did not keep it and gave no reason".
 */

type Runner = GateRun["runner"];

export class NotRead {
  /** Why no store was read at all; every runner's lookup gives nothing. */
  readonly #all: string | undefined;
  readonly #runners = new Map<Runner, string>();
  readonly #files: { readonly project: string; readonly path: string; readonly reason: string }[] =
    [];
  readonly #decided: KeepOptions["decided"];
  #keeper: KeeperDecisions = { kept: [], notKept: [] };

  constructor(all: string | undefined, decided: KeepOptions["decided"]) {
    this.#all = all;
    this.#decided = decided;
  }

  /** Why no store was read, when none was. */
  get all(): string | undefined {
    return this.#all;
  }

  /** Why `runner`'s lookup read nothing; `undefined` when it read the stores. */
  why(runner: Runner): string | undefined {
    return this.#runners.get(runner) ?? this.#all;
  }

  /** `runner`'s lookup failed with `why`. */
  failed(runner: Runner, why: string): void {
    this.#runners.set(runner, why);
  }

  /** Each file `run` completed, not kept because its runner read no store. */
  ran(run: GateRun, why: string): void {
    const reason = `the stores were not read: ${why}`;
    for (const ref of run.report.completedFiles) this.#files.push({ ...ref, reason });
    this.#tell();
  }

  /** `KeepOptions.decided` for the keeper: its decisions, with these files after them. */
  keeperDecided(): KeepOptions["decided"] {
    if (this.#decided === undefined) return undefined;
    return (so) => {
      this.#keeper = so;
      this.#tell();
    };
  }

  /** The files not kept here, by path, as `Keeper.notKeptFiles` gives its own. */
  files(): ReadonlyMap<string, string> {
    return new Map(this.#files.map((f) => [f.path, f.reason]));
  }

  #tell(): void {
    try {
      this.#decided?.({ ...this.#keeper, notKept: [...this.#keeper.notKept, ...this.#files] });
    } catch {
      // A listener's failure only costs its own record, as the keeper's does.
    }
  }
}
