import { statSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import type { DevEnvironment } from "vite";
import type { TestProject, Vitest } from "vitest/node";
import type { WorktreePaths } from "../../core/fs/worktree-paths.js";
import type { AbsolutePath } from "../../core/types/common.js";
import type { TestFileRef } from "../../core/types/keys.js";
import { resolutionCandidates } from "./graph.js";
import { resolveExtensions } from "./project.js";
import { sourceOf } from "./sources.js";

/** What a worker asks for a module: the same function in every project that shares a server. */
type Fetcher = (
  url: string,
  importer: string | undefined,
  environment: DevEnvironment,
  ...rest: unknown[]
) => Promise<unknown>;

/** Complete when the import fails: a run that crashes leaves a closed instance. */
interface Failed {
  /** Every path that would have resolved it. */
  readonly paths: readonly AbsolutePath[];
  /** The files that reach the importer, itself among them. */
  readonly above: ReadonlySet<AbsolutePath>;
}

/**
 * Row 032-609: the imports of a run that found no file. A specifier that the
 * test computes stands in no transform, so no closure names its missing
 * target, and the worker asks Vite for it, so the recorder sees no read
 * either. Without its paths the pass of a test that expects the import to
 * fail stays when the file appears.
 */
export class FailedImports {
  readonly #wrappers = new WeakMap<Fetcher, Fetcher>();
  readonly #ours = new WeakSet<Fetcher>();
  #failed: Failed[] = [];

  constructor(private readonly paths: WorktreePaths) {}

  /** Before each run: a project server can come later. A Vitest without this function is left alone. */
  attach(vitest: Vitest): void {
    for (const project of vitest.projects) {
      const owner = project as TestProject & { _fetcher?: Fetcher };
      const fetch = owner._fetcher;
      if (typeof fetch !== "function" || this.#ours.has(fetch)) continue;
      const wrapper = this.#wrappers.get(fetch) ?? this.#watch(fetch, project);
      this.#wrappers.set(fetch, wrapper);
      this.#ours.add(wrapper);
      owner._fetcher = wrapper;
    }
  }

  #watch(fetch: Fetcher, project: TestProject): Fetcher {
    const { root } = project.config;
    const extensions = resolveExtensions(project);
    return async (url, importer, environment, ...rest) => {
      try {
        return await fetch(url, importer, environment, ...rest);
      } catch (error) {
        const targets = this.#targets(url, root);
        if (targets.length > 0) {
          const paths = targets.flatMap((target) => resolutionCandidates(target, extensions));
          this.#failed.push({ paths, above: importersOf(importer, environment, this.paths) });
        }
        throw error;
      }
    };
  }

  /** The runner made a relative URL absolute. It can start at the disk's root or at the project's. */
  #targets(url: string, root: string): AbsolutePath[] {
    const path = pathOf(url);
    if (path === null) return [];
    const named = path.startsWith(`${root}/`) ? [path] : [path, join(root, path)];
    return named.filter(
      (target) =>
        this.paths.isProjectFile(target) &&
        // A file that is there failed for what it holds.
        statSync(target, { throwIfNoEntry: false })?.isFile() !== true,
    );
  }

  /**
   * What they looked for, by each file of `completed` that reaches the
   * importer. One that no file reaches (a setup file, a module that was itself
   * imported by a computed name) counts for all of them.
   */
  take(completed: readonly TestFileRef[]): Map<AbsolutePath, Set<AbsolutePath>> {
    const failed = this.#failed;
    this.#failed = [];
    const out = new Map<AbsolutePath, Set<AbsolutePath>>();
    const files = completed.map((file) => this.paths.toAbsolute(file.path));
    for (const { paths, above } of failed) {
      const reaching = files.filter((file) => above.has(file));
      for (const file of reaching.length > 0 ? reaching : files) {
        const looked = out.get(file) ?? new Set();
        out.set(file, looked);
        for (const path of paths) looked.add(path);
      }
    }
    return out;
  }
}

function pathOf(url: string): AbsolutePath | null {
  if (url.includes("\0")) return null;
  const path = url.replace(/[?#].*$/s, "");
  if (path.startsWith("file:")) {
    try {
      return fileURLToPath(path);
    } catch {
      return null;
    }
  }
  if (path.startsWith("/@fs/")) return path.slice("/@fs".length);
  return path.startsWith("/") && !path.startsWith("/@") ? path : null;
}

/** `importer` and every file above it in the module graph. */
function importersOf(
  importer: string | undefined,
  environment: DevEnvironment,
  paths: WorktreePaths,
): Set<AbsolutePath> {
  const file = importer === undefined ? null : sourceOf(pathOf(importer) ?? importer, paths);
  const files = new Set<AbsolutePath>();
  if (file === null) return files;
  const queue = [...(environment.moduleGraph.getModulesByFile(file) ?? [])];
  const seen = new Set(queue);
  files.add(file);
  for (let module = queue.pop(); module !== undefined; module = queue.pop()) {
    if (module.file !== null) files.add(module.file);
    for (const above of module.importers) {
      if (seen.has(above)) continue;
      seen.add(above);
      queue.push(above);
    }
  }
  return files;
}
