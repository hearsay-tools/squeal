import { isAbsolute } from "node:path";
import type { Vitest } from "vitest/node";
import { mapConcurrent } from "../../core/fs/concurrency.js";
import type { WorktreePaths } from "../../core/fs/worktree-paths.js";
import { environments, sourceOf } from "./sources.js";

/** A plugin container's `resolveId`, whatever options its Vite version passes. */
type Resolve = (id: string, importer?: string, ...rest: unknown[]) => Promise<unknown>;

/** One import as Vite asked for it, and where it led. */
interface Asked {
  readonly id: string;
  readonly importer: string | undefined;
  readonly rest: readonly unknown[];
  /** The path or module it led to; `null`: nowhere. */
  readonly answer: Promise<string | null>;
}

interface Container {
  readonly resolve: Resolve;
  /** By importing file or virtual module, then by specifier. */
  readonly asked: Map<string, Map<string, Asked>>;
  /** What the module graph and a worker asked for without an importer. */
  readonly urls: Map<string, Asked>;
}

/** Vite's own memory of what a URL led to, also when it led nowhere. */
export interface UrlMemory {
  readonly urlToModuleMap: Map<string, unknown>;
  readonly _unresolvedUrlToModuleMap?: unknown;
}

/**
 * Row 032-718: a cached transform holds each import as it was resolved, and
 * a new file can take an import over under a name that the import does not
 * have: the first of several tsconfig `paths` targets, one of `rootDirs`, a
 * `moduleSuffixes` name, or whatever a plugin makes of it. The specifier is
 * not in the transform. So each question that Vite's plugin container
 * answered is kept, and asked again after an add, a delete or an edited
 * `package.json`: what decides is the project's own resolver, not a rule about
 * names. Each file asks for itself, not its folder: `tsconfig` references can
 * give two files of one folder different `paths`.
 */
export class AskedImports {
  readonly #containers = new WeakMap<object, Container>();

  constructor(private readonly paths: WorktreePaths) {}

  /** Before any transform, as `SourceStamps.attach`. Idempotent. */
  attach(vitest: Vitest): void {
    for (const { pluginContainer } of environments(vitest)) {
      if (this.#containers.has(pluginContainer)) continue;
      const resolve = pluginContainer.resolveId.bind(pluginContainer) as Resolve;
      const asked: Container["asked"] = new Map();
      const urls: Container["urls"] = new Map();
      this.#containers.set(pluginContainer, { resolve, asked, urls });
      const kept: Resolve = (id, importer, ...rest) => {
        const answer = resolve(id, importer, ...rest);
        const question = { id, importer, rest, answer: answer.then(leadsTo, () => null) };
        const file = importer === undefined ? null : importing(importer, this.paths);
        if (importer === undefined) urls.set(id, question);
        else if (file !== null) {
          const ids = asked.get(file) ?? new Map<string, Asked>();
          asked.set(file, ids);
          ids.set(id, question);
        }
        return answer;
      };
      pluginContainer.resolveId = kept as typeof pluginContainer.resolveId;
    }
  }

  /** `file` is transformed anew, and asks for its imports again. */
  forget(files: Iterable<string>, vitest: Vitest): void {
    const gone = [...files];
    for (const { pluginContainer } of environments(vitest)) {
      const asked = this.#containers.get(pluginContainer)?.asked;
      for (const file of gone) asked?.delete(file);
    }
  }

  /**
   * The files and virtual modules with an import that leads elsewhere now. The module graph forgets
   * each URL that does, so the next request resolves it again.
   */
  async moved(vitest: Vitest): Promise<Set<string>> {
    const moved = new Set<string>();
    for (const { pluginContainer, moduleGraph } of environments(vitest)) {
      const container = this.#containers.get(pluginContainer);
      if (container === undefined) continue;
      const leadsElsewhere = async ({ id, importer, rest, answer }: Asked) => {
        const now = container.resolve(id, importer, ...rest).then(leadsTo, () => null);
        return (await now) !== (await answer);
      };
      const imports = [...container.asked].flatMap(([file, ids]) =>
        [...ids.values()].map((asked) => ({ file, asked })),
      );
      await mapConcurrent(imports, async ({ file, asked }) => {
        if (!moved.has(file) && (await leadsElsewhere(asked))) moved.add(file);
      });
      const memory = moduleGraph as unknown as UrlMemory;
      await mapConcurrent(container.urls.values(), async (asked) => {
        if (!(await leadsElsewhere(asked))) return;
        container.urls.delete(asked.id);
        memory.urlToModuleMap.delete(asked.id);
        const unresolved = memory._unresolvedUrlToModuleMap;
        if (unresolved instanceof Map) unresolved.delete(asked.id);
      });
    }
    return moved;
  }
}

/**
 * The project file that an importer names, or a virtual module as the module
 * graph files it (row 032-771). `null` for a file that is not the project's.
 */
function importing(importer: string, paths: WorktreePaths): string | null {
  const id = importer.replace(/[?#].*$/s, "");
  return sourceOf(importer, paths) ?? (isAbsolute(id.replace(/^\0/, "")) ? null : id);
}

function leadsTo(answer: unknown): string | null {
  const id = (answer as { readonly id?: unknown } | null)?.id;
  return typeof id === "string" ? id : null;
}
