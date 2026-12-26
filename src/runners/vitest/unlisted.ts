import type { TestProject, Vitest } from "vitest/node";
import type { AbsolutePath } from "../../core/types/common.js";

/**
 * Row 011-493 (011 C4 case 1 and C14, amended 2026-12-06): the paths among
 * `paths` that some project's test globs include, and its excludes leave in,
 * while its cached listing lacks them. A project with no cached listing has
 * none to lack them: its next listing globs anyway. When any is found, the
 * specifications cache is dropped, so the next `testFiles` globs again.
 *
 * Live on 0.1.759 (`research/issue-161-live.md`): a listing that left out an
 * added test file was never asked again, through the file's own edit.
 */
export function relistFor(vitest: Vitest, paths: readonly AbsolutePath[]): AbsolutePath[] {
  const unlisted = paths.filter((abs) =>
    vitest.projects.some((project) => lacksTestFile(project, abs)),
  );
  if (unlisted.length > 0) vitest.clearSpecificationsCache();
  return unlisted;
}

/** The project's cached listing of test files, `null` before one is made. */
export const listedTestFiles = (project: TestProject): readonly string[] | null =>
  (project as unknown as { testFilesList: readonly string[] | null }).testFilesList;

function lacksTestFile(project: TestProject, abs: AbsolutePath): boolean {
  // Read before the match: `matchesTestGlob` adds a match to the cached listing.
  const cached = listedTestFiles(project);
  return cached !== null && !cached.includes(abs) && mayBeTestFile(project, abs);
}

/**
 * Row 011-486 (gh-348): whether `file` may match the project's test globs.
 * Under `includeSource` Vitest reads a matching file for in-source tests,
 * the one step of the match that can throw; a deleted file cannot be read,
 * and may have held some, so it counts: the listing is dropped, and the
 * next listing globs again and meets any error that stays.
 */
export function mayBeTestFile(project: TestProject, file: AbsolutePath): boolean {
  try {
    return project.matchesTestGlob(file, () => "");
  } catch {
    return true;
  }
}
