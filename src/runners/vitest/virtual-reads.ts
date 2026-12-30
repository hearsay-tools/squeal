import { existsSync, statSync } from "node:fs";
import type { Vitest } from "vitest/node";
import type { WorktreePaths } from "../../core/fs/worktree-paths.js";
import type { AbsolutePath } from "../../core/types/common.js";
import type { TestFileRef } from "../../core/types/keys.js";
import { resolutionBases, resolutionCandidates } from "./graph.js";
import type { ImportReads } from "./runtime-imports.js";
import { type Environment, environments, isUrlOf, sourceOf, virtualModules } from "./sources.js";
import { cachedTransform } from "./stale.js";
import { listedTestFiles } from "./unlisted.js";

/** What each test file looked at beside its own reads, by its path. */
export type Looked = Map<AbsolutePath, Set<AbsolutePath>>;

/**
 * Row 032-772: the files that only a virtual module names, for each file of
 * `testFiles` that reaches it. Its plugin read them, or looked for them in
 * vain, in this process, where the recorder sees nothing, and the closure ends
 * at a virtual module. So no key followed them. An import that is there is left
 * out, since the worker loads it. A missing one counts with every path that
 * would resolve it. What a setup file reaches counts for all of them.
 *
 * Row 032-771: with a file that it imports dynamically, and that was loaded,
 * go the missing paths that would take the import over. The closure goes on
 * through its static imports only.
 */
export function virtualReads(
  vitest: Vitest,
  testFiles: readonly TestFileRef[],
  paths: WorktreePaths,
): Looked {
  const out: Looked = new Map();
  for (const environment of environments(vitest)) {
    const projects = vitest.projects.filter((p) =>
      Object.values(p.vite.environments).includes(environment),
    );
    const names = new Set(projects.map((p) => p.name));
    const files = testFiles
      .filter((ref) => names.has(ref.project))
      .map((ref) => paths.toAbsolute(ref.path));
    if (files.length === 0) continue;
    const listed = new Set([...files, ...projects.flatMap((p) => listedTestFiles(p) ?? [])]);
    const extensions = environment.config.resolve.extensions;
    // An edit during the run drops code that the run has loaded.
    const declared = virtualModules(environment, paths, true);
    for (const [id, module] of environment.moduleGraph.idToModuleMap) {
      if (sourceOf(id, paths) !== null) continue;
      const named = [...(declared.get(id) ?? [])].flatMap(([file, imported]) => {
        const stat = statSync(file, { throwIfNoEntry: false });
        if (stat) return imported || stat.isDirectory() ? [] : [file];
        return imported === false ? [file] : resolutionCandidates(file, extensions);
      });
      const read = [...named, ...overtaking(module, paths, extensions)];
      if (read.length === 0) continue;
      const above = modulesAbove(environment, id);
      const isTest = ({ file }: Node) => file !== null && listed.has(file);
      const tests = new Set(above.filter(isTest).map((node) => node.file));
      // A setup file, or what no import statement names: any test may reach it.
      const any =
        tests.size === 0 || above.some((node) => node.importers.size === 0 && !isTest(node));
      for (const file of any ? files : files.filter((file) => tests.has(file))) {
        const looked = out.get(file) ?? new Set();
        out.set(file, looked);
        for (const path of read) looked.add(path);
      }
    }
  }
  return out;
}

type Node = NonNullable<ReturnType<Environment["moduleGraph"]["getModuleById"]>>;

/** The missing paths that would take over what `module` imported dynamically. */
function overtaking(
  module: Node,
  paths: WorktreePaths,
  extensions: readonly string[],
): AbsolutePath[] {
  const code = cachedTransform(module);
  const dynamic = code && (code.dynamicDeps ?? []);
  if (dynamic?.length === 0) return [];
  return (
    [...module.importedModules]
      .filter((to) => cachedTransform(to) !== null)
      .filter((to) => dynamic === null || dynamic.some((dep) => isUrlOf(to, dep)))
      .flatMap((to) => sourceOf(to.id ?? "", paths) ?? [])
      // Named in full, it is what the import means as long as it is there.
      .flatMap((file) => resolutionBases(file, extensions).filter((base) => base !== file))
      .flatMap((base) => resolutionCandidates(base, extensions))
      .filter((path) => !existsSync(path))
  );
}

/** Module `id` and the modules that import it, directly or not. */
function modulesAbove(environment: Environment, id: string): Node[] {
  const module = environment.moduleGraph.getModuleById(id);
  const found = new Set(module ? [module] : []);
  // A set hands out what is added while it is walked.
  for (const node of found) for (const above of node.importers) found.add(above);
  return [...found];
}

/** `into` with everything `more` has. */
export function withLooked(
  into: Map<AbsolutePath, ImportReads>,
  more: Looked,
): Map<AbsolutePath, ImportReads> {
  for (const [file, paths] of more) {
    const all = into.get(file) ?? {
      paths: new Set(),
      missed: new Set(),
      modules: new Set(),
      other: new Set(),
    };
    into.set(file, all);
    for (const path of paths) {
      all.paths.add(path);
      all.other.add(path);
    }
  }
  return into;
}
