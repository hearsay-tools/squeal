import { dirname, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { compare } from "../../core/fs/compare.js";
import type { WorktreePaths } from "../../core/fs/worktree-paths.js";
import { testFileId } from "../../core/keys/reverse-index.js";
import type { AbsolutePath, RelativePath } from "../../core/types/common.js";
import type { TestFileRef } from "../../core/types/keys.js";
import type { ObservedInputs } from "../../core/types/runner.js";

/** Where Squeal's own recorders and hosts are, in the source and in a bundle. */
const OWN = `${dirname(dirname(fileURLToPath(import.meta.url)))}${sep}`;

/**
 * Row 032-880: of the files that a test loaded, by their real paths, those outside the worktree.
 * The core takes the test's result away for one behind a link of the project, since nothing
 * tells of an edit there. Installed packages have a key of their own.
 */
export function outsideOf(loaded: Iterable<string>, paths: WorktreePaths): AbsolutePath[] {
  const root = paths.toAbsolute("" as RelativePath);
  const foreign = (path: string) =>
    path.startsWith(sep) &&
    path !== root &&
    !path.startsWith(`${root}${sep}`) &&
    !path.startsWith(OWN) &&
    !path.split(sep).includes("node_modules");
  return [...new Set(loaded)].filter(foreign).sort(compare) as AbsolutePath[];
}

/** `observed` with what each file of `completed` loaded outside the worktree, in a new row for one without. */
export function withOutside(
  observed: readonly ObservedInputs[],
  loaded: Iterable<{ readonly testFile: TestFileRef; readonly outside: readonly AbsolutePath[] }>,
  completed: readonly TestFileRef[],
): ObservedInputs[] {
  const rows = [...observed];
  const done = new Set(completed.map(testFileId));
  for (const { testFile, outside } of loaded) {
    if (outside.length === 0 || !done.has(testFileId(testFile))) continue;
    const same = (o: ObservedInputs) => testFileId(o.testFile) === testFileId(testFile);
    const at = rows.findIndex(same);
    const row = rows[at] ?? { testFile, paths: [], directories: [] };
    const all = [...new Set([...(row.outside ?? []), ...outside])].sort(compare);
    rows.splice(at < 0 ? rows.length : at, 1, { ...row, outside: all });
  }
  return rows;
}
