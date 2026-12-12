import { COMMAND_LINE_PATH_BYTES, commandLineBytes } from "../../core/fs/command-line.js";
import type { TestFileRef } from "../../core/types/keys.js";

/**
 * A tier in batches of `size` files, in the order given; a file `alone`
 * names gets one of its own (spec 007 D6, spec 001's Jest batches). Row
 * 018-111: each batch's test file arguments (`argOf`) also stay within
 * `COMMAND_LINE_PATH_BYTES`, so a large `batchSize` or long paths start
 * another batch instead of a command line the system refuses (`spawn
 * E2BIG`). A file whose argument alone is past the bound gets a batch of
 * its own: its line is as short as it can be.
 */
export function splitTier(
  files: readonly TestFileRef[],
  size: number,
  argOf: (testFile: TestFileRef) => string,
  alone?: (testFile: TestFileRef) => boolean,
): TestFileRef[][] {
  const batches: TestFileRef[][] = [];
  let open: TestFileRef[] = [];
  let bytes = 0;
  const close = () => {
    if (open.length > 0) batches.push(open);
    open = [];
    bytes = 0;
  };
  for (const file of files) {
    if (alone?.(file) === true) {
      batches.push([file]);
      continue;
    }
    const cost = commandLineBytes(argOf(file));
    if (bytes + cost > COMMAND_LINE_PATH_BYTES) close();
    open.push(file);
    bytes += cost;
    if (open.length >= Math.max(1, size)) close();
  }
  close();
  return batches;
}
