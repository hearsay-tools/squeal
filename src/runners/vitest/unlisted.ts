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

function lacksTestFile(project: TestProject, abs: AbsolutePath): boolean {
  // Read before the match: `matchesTestGlob` adds a match to the cached listing.
  const cached = (project as unknown as { testFilesList: readonly string[] | null }).testFilesList;
  if (cached === null || cached.includes(abs)) return false;
  try {
    return project.matchesTestGlob(abs);
  } catch {
    // Under `includeSource` the match reads the file; one that cannot be read lists again,
    // and that listing meets any error that stays (row 011-486).
    return true;
  }
}
