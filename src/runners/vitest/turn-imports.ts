import type { TestProject } from "vitest/node";
import type { AbsolutePath } from "../../core/types/common.js";
import { type ImportsOf, type ModuleImports, moduleImports, servedTransform } from "./graph.js";

/**
 * Row 032-1379: what the walks of one turn (`Turn.answer`) read of each module's
 * transform, worked out once. Tests of one project load mostly the same modules,
 * so 338 walks worked out the imports of some 1,000 modules 338 times.
 *
 * Only what follows from the transform and the settings is shared. What the disk
 * says is not: whether a file is there, and where a `require` leads, each walk
 * asks for itself (`targetsNow`). A file that comes while the walks go on can
 * bring others, and no later look would find that a key lacks them.
 *
 * A run that begins or ends beside the turn drops the transforms of files that
 * have other bytes now. A walk names the bytes of each file as it ends, so its
 * imports must be of those. An answer therefore counts only while Vite still
 * serves the transform it was read from. One that Vite does not serve, as of a
 * file with a syntax error, is worked out each time.
 */
export class TurnImports {
  /** Per project: two can resolve the same dependency by other settings. */
  readonly #known = new Map<TestProject, Map<AbsolutePath, Promise<ModuleImports>>>();

  readonly of: ImportsOf = async (project, file) => {
    let known = this.#known.get(project);
    if (known === undefined) {
      known = new Map();
      this.#known.set(project, known);
    }
    const last = known.get(file);
    if (last !== undefined) {
      const imports = await last;
      const { transform } = imports;
      if (transform !== null && transform === servedTransform(project, file)) return imports;
    }
    const asked = moduleImports(project, file);
    known.set(file, asked);
    return asked;
  };
}
