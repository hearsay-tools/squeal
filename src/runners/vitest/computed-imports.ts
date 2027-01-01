import type { DevEnvironment, EnvironmentModuleNode } from "vite";
import type { AbsolutePath } from "../../core/types/common.js";
import { fileOfUrl } from "./urls.js";

/** One import whose target no transform of the importer names. */
interface Edge {
  readonly above: readonly EnvironmentModuleNode[];
  readonly target: EnvironmentModuleNode;
}

/** What one importer asked for in this run. */
interface Asked {
  readonly nodes: readonly EnvironmentModuleNode[];
  /** What its transforms name. */
  readonly named: ReadonlySet<EnvironmentModuleNode>;
  /** Targets already sorted: a worker asks again for each import statement. */
  readonly seen: Set<EnvironmentModuleNode>;
}

/** Files the run loaded by a computed name, and the files above the import. */
export interface Computed {
  readonly files: ReadonlySet<AbsolutePath>;
  readonly above: ReadonlySet<AbsolutePath>;
}

/**
 * Row 032-621: the imports of a run whose specifier the test computed.
 * Such a target stands in no transform, so no closure holds it, and the
 * worker gets its code from Vite, so the recorder sees no read. Coverage
 * lists what a worker loaded (spec 022 D1); without it, or with
 * `isolate: false`, only the request for the module names the file.
 */
export class ComputedImports {
  #asked = new WeakMap<DevEnvironment, Map<string, Asked>>();
  #edges: Edge[] = [];
  readonly #by = new Map<EnvironmentModuleNode, EnvironmentModuleNode[]>();
  /** What such an import loaded, with all that it imports in turn. */
  readonly #below = new Set<EnvironmentModuleNode>();

  clear(): void {
    this.#asked = new WeakMap();
    this.#edges = [];
    this.#by.clear();
    this.#below.clear();
  }

  /** After Vite served the module `id` to `importer`. True for the first load by a computed name. */
  note(id: string, importer: string, environment: DevEnvironment): boolean {
    const target = environment.moduleGraph.getModuleById(id);
    if (target === undefined) return false;
    const asked = this.#importer(importer, environment);
    if (asked.seen.has(target)) return false;
    asked.seen.add(target);
    if (!this.plain(target, importer, environment)) this.#below.add(target);
    if (asked.named.has(target)) return false;
    this.#edges.push({ above: asked.nodes, target });
    this.#by.set(target, [...(this.#by.get(target) ?? []), ...asked.nodes]);
    return true;
  }

  /** Is this an import that stands in a file, with no computed name above it in this run? */
  plain(module: EnvironmentModuleNode, importer: string, environment: DevEnvironment): boolean {
    const { named, nodes } = this.#importer(importer, environment);
    return named.has(module) && !nodes.some((node) => this.#below.has(node));
  }

  #importer(importer: string, environment: DevEnvironment): Asked {
    let importers = this.#asked.get(environment);
    if (importers === undefined) {
      importers = new Map();
      this.#asked.set(environment, importers);
    }
    let asked = importers.get(importer);
    if (asked === undefined) {
      const nodes = nodesOf(importer, environment);
      const named = new Set(nodes.flatMap((node) => [...node.importedModules]));
      asked = { nodes, named, seen: new Set() };
      importers.set(importer, asked);
    }
    return asked;
  }

  /** `importer` and every file above it, through the computed imports of this run too. */
  above(importer: string | undefined, environment: DevEnvironment): Set<AbsolutePath> {
    return this.#above(importer === undefined ? [] : nodesOf(importer, environment));
  }

  #above(nodes: readonly EnvironmentModuleNode[]): Set<AbsolutePath> {
    return filesOf(reached(nodes, (node) => [...node.importers, ...(this.#by.get(node) ?? [])]));
  }

  /** What was imported so far, each with all that it imports in turn. */
  take(): Computed[] {
    return this.#edges.map(({ above, target }) => ({
      files: filesOf(reached([target], (node) => node.importedModules)),
      above: this.#above(above),
    }));
  }
}

function nodesOf(importer: string, environment: DevEnvironment): EnvironmentModuleNode[] {
  return [...(environment.moduleGraph.getModulesByFile(fileOfUrl(importer) ?? importer) ?? [])];
}

function reached(
  from: readonly EnvironmentModuleNode[],
  next: (node: EnvironmentModuleNode) => Iterable<EnvironmentModuleNode>,
): Set<EnvironmentModuleNode> {
  const seen = new Set(from);
  for (const node of seen) for (const other of next(node)) seen.add(other);
  return seen;
}

function filesOf(nodes: ReadonlySet<EnvironmentModuleNode>): Set<AbsolutePath> {
  const files = new Set<AbsolutePath>();
  for (const { file } of nodes) if (file?.startsWith("/") === true) files.add(file);
  return files;
}
