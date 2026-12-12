/*
 * Row 018-111: one bound for every list of paths Squeal puts on a child's
 * command line: git's pathspecs (`fitsPathspecs`, row 018-108; the remote
 * tree's `treePathsFor`) and a runner's test files (`splitTier`). A command
 * line holds about 2 MB on Linux and 32,767 UTF-16 units on Windows. A
 * path counts its UTF-8 bytes, never fewer than its UTF-16 units, and one
 * for its separator. 16 KiB of them leaves the other half of a Windows line
 * for the executable, the other arguments and the quotes Windows puts
 * around a path with a space: two units more, so a path of 4 bytes or more
 * takes under 1.4 times its count. The bound is the same on every
 * platform, so a tier runs in the same processes everywhere.
 */

/** Most bytes of paths, each counted by `commandLineBytes`, a caller puts on one command line. */
export const COMMAND_LINE_PATH_BYTES = 16 * 1024;

/** What `arg` takes of `COMMAND_LINE_PATH_BYTES`: its UTF-8 bytes and a separator. */
export function commandLineBytes(arg: string): number {
  return Buffer.byteLength(arg) + 1;
}

/** Whether `args` together fit `COMMAND_LINE_PATH_BYTES`. */
export function fitsCommandLine(args: readonly string[]): boolean {
  let bytes = 0;
  for (const arg of args) {
    bytes += commandLineBytes(arg);
    if (bytes > COMMAND_LINE_PATH_BYTES) return false;
  }
  return true;
}
