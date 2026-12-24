import { existsSync } from "node:fs";
import { join } from "node:path";
import type { TestProject, TestSpecification } from "vitest/node";
import type { AbsolutePath } from "../../core/types/common.js";

/** Vitest 4's private `getTestDependencies`: the files one test file reaches. */
export type TestDependencies = (spec: TestSpecification) => Promise<Pick<Set<string>, "has">>;

/** The answer for a test file that reaches no changed file; Vitest asks about changed files only. */
const NOTHING: ReadonlySet<string> = new Set();

/**
 * Row 032-580: what Vitest 4's `getTestDependencies` answers about `changed`, for every one of
 * `listed`, from one walk of each project's module graph. Vitest 4 walks the graph again for each
 * test file: 6 to 10 s after every edit with 2,471 of them.
 *
 * The walk goes forward from all listed test files at once and notes who imports whom; then it
 * goes back from the changed files. An edge is Vitest's own: a static or dynamic import of the
 * file's SSR transform, that is on disk and not under `node_modules`. A failed transform rejects,
 * as there. Everything it holds belongs to one call, so no answer is older than the edit.
 */
export function sharedDependencies(
  listed: readonly TestSpecification[],
  changed: readonly AbsolutePath[],
): TestDependencies {
  const projects = new Map<TestProject, Promise<ReadonlySet<string>>>();
  const reached: ReadonlySet<string> = new Set(changed);
  return async ({ project, moduleId }) => {
    let importers = projects.get(project);
    if (importers === undefined) {
      const tests = listed.filter((spec) => spec.project === project).map((spec) => spec.moduleId);
      importers = importersOf(project, tests, changed);
      projects.set(project, importers);
    }
    return (await importers).has(moduleId) ? reached : NOTHING;
  };
}

/** The files `tests` reach that import one of `changed`, directly or not. */
async function importersOf(
  project: TestProject,
  tests: readonly string[],
  changed: readonly string[],
): Promise<ReadonlySet<string>> {
  const importers = new Map<string, string[]>();
  /** Whether Vitest follows an import of this file. */
  const followed = new Map<string, boolean>();
  const visited = new Set<string>();
  const visit = async (file: string): Promise<void> => {
    if (visited.has(file)) return;
    visited.add(file);
    const imports: string[] = [];
    for (const target of await importedBy(project, file)) {
      let follow = followed.get(target);
      if (follow === undefined) {
        follow = !target.includes("node_modules") && existsSync(target);
        followed.set(target, follow);
      }
      if (!follow) continue;
      const known = importers.get(target);
      if (known === undefined) importers.set(target, [file]);
      else known.push(file);
      imports.push(target);
    }
    await Promise.all(imports.map(visit));
  };
  await Promise.all(tests.map(visit));

  const found = new Set<string>();
  const queue = [...changed];
  for (let file = queue.pop(); file !== undefined; file = queue.pop()) {
    for (const importer of importers.get(file) ?? []) {
      if (found.has(importer)) continue;
      found.add(importer);
      queue.push(importer);
    }
  }
  return found;
}

/** The import targets of a file's SSR transform as paths, by Vitest 4's own rule. */
async function importedBy(project: TestProject, file: string): Promise<string[]> {
  const { ssr } = project.vite.environments;
  const transformed =
    ssr.moduleGraph.getModuleById(file)?.transformResult ?? (await ssr.transformRequest(file));
  if (!transformed) return [];
  const urls = [...(transformed.deps ?? []), ...(transformed.dynamicDeps ?? [])];
  return urls.map((url) =>
    url.startsWith("/@fs/")
      ? url.slice(process.platform === "win32" ? 5 : 4)
      : join(project.config.root, url),
  );
}
