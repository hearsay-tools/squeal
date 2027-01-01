import { existsSync } from "node:fs";
import type { TestProject } from "vitest/node";
import type { AbsolutePath } from "../../core/types/common.js";
import { type Hops, type ImportTargets, importTargets, servedTransform } from "./graph.js";

/**
 * Row 032-1379: what the walks of one turn (`Turn.answer`) found of each file,
 * worked out once. Tests of one project load mostly the same modules, so 338
 * walks worked out the imports of some 1,000 modules 338 times.
 *
 * The walks of a turn begin together, on one instance. So whatever one of them
 * finds, every other that is still under way could have found itself at that
 * moment. Nothing is kept for the next turn: between two turns an edit can come.
 *
 * Within a turn one thing still moves: a run that begins or ends beside it drops
 * the transforms of files that have other bytes now. A walk names the bytes of
 * each file as it ends, so its imports must be of those. An answer therefore
 * counts only while Vite still serves the transform it was read from. One that
 * Vite does not serve, as of a file with a syntax error, is worked out each time.
 */
export class TurnHops implements Hops {
  readonly #there = new Map<AbsolutePath, boolean>();
  /** Per project: two can resolve the same dependency by other settings. */
  readonly #targets = new Map<TestProject, Map<AbsolutePath, Promise<ImportTargets>>>();

  exists(file: AbsolutePath): boolean {
    let there = this.#there.get(file);
    if (there === undefined) {
      there = existsSync(file);
      this.#there.set(file, there);
    }
    return there;
  }

  async of(project: TestProject, file: AbsolutePath): Promise<ImportTargets> {
    let known = this.#targets.get(project);
    if (known === undefined) {
      known = new Map();
      this.#targets.set(project, known);
    }
    const last = known.get(file);
    if (last !== undefined) {
      const hop = await last;
      if (hop.transform !== null && hop.transform === servedTransform(project, file)) return hop;
    }
    const asked = importTargets(project, file);
    known.set(file, asked);
    return asked;
  }
}
