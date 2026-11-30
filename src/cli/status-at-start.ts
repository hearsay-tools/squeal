import { withStores } from "../core/commit/at-keys-checkout.js";
import { pidNamespace } from "../core/delivery/harness-process.js";
import { TREE_PRINT_TIMEOUT_MS, treePrint } from "../core/delivery/stopped.js";
import { resolveCommonDir, worktreeIdFor } from "../core/fs/git-layout.js";
import { readStop } from "../core/presence/stored.js";
import { holderGone, holdName } from "../core/scheduler/command-hold.js";
import { readCommandHolds } from "../core/scheduler/hold-rows.js";
import type { AbsolutePath } from "../core/types/common.js";
import type { Store } from "../core/types/store.js";
import type { CliIo } from "./main.js";
import { startCommand } from "./start.js";
import { SPAWN_WAIT_MS } from "./start-ready.js";
import { STOP_BOUNDS } from "./stop.js";
import { BUSY_BOUND_MS } from "./store-writes.js";

/*
 * Spec 023 D7.3 (row 023-40; review wave-23 B1 and S1; row 023-40c, D7.3
 * as amended 2026-11-21): how a `status --at` call starts the working
 * tree's daemon, as `squeal start` starts one, its waits cut to what is
 * left of the call's, but never while the user stopped it (`squeal stop`,
 * `--until-start` too) or a command holds it (`squeal hold`): the call
 * leaves both as they are (the coordinator's decision of 2026-11-21).
 */

/**
 * Review wave-23 S1: why the working tree's daemon must not be started
 * now, `null` when it may: the user stopped it and the mark holds as a
 * hook boundary reads it (`stopHolds`: `--until-start`, or the tree as it
 * was at the stop), or a command holds it whose process lives and whose
 * bound has not passed.
 */
export async function worktreeStops(root: AbsolutePath): Promise<string | null> {
  const commonDir = resolveCommonDir(root);
  if (commonDir === null) return null;
  return withStores(commonDir, async (main) => (main === null ? null : stopsOf(main, root)));
}

async function stopsOf(main: Store, root: AbsolutePath): Promise<string | null> {
  const id = worktreeIdFor(root);
  const mark = readStop(main, id);
  if (mark !== null) {
    const tree = mark.untilStart === true ? null : await treePrint(root, TREE_PRINT_TIMEOUT_MS);
    if (mark.untilStart === true || tree === null || tree === mark.tree)
      return "the daemon is stopped (squeal stop); squeal start resumes it";
  }
  const namespace = pidNamespace();
  const now = Date.now();
  const held = readCommandHolds(main, id).filter(
    (entry) => entry.until > now && !holderGone(entry, namespace),
  );
  const first = held[0];
  if (first === undefined) return null;
  return `the daemon is held (squeal hold ${holdName(first)}); it validates again when the command ends`;
}

/**
 * `squeal start <root>`, its status output dropped, each of its waits
 * ending by `bound` (row 023-40c): its error lines are
 * the answer, and on success its stderr lines (a warning) go to `note`.
 */
export async function quietStart(
  root: AbsolutePath,
  note: (text: string) => void,
  bound: number = Number.POSITIVE_INFINITY,
): Promise<string | null> {
  const errors: string[] = [];
  const io: CliIo = { stdout: () => undefined, stderr: (text) => errors.push(text) };
  // Row 023-40c (D7.3 as amended): every wait of the start gets what is left of the call's.
  const left = (ms: number) => Math.max(0, Math.min(ms, bound - Date.now()));
  const bounds = {
    socketMs: left(STOP_BOUNDS.socketMs),
    lockMs: left(STOP_BOUNDS.lockMs),
    leftoversMs: left(STOP_BOUNDS.leftoversMs),
  };
  const code = await startCommand([root], io, bounds, left(BUSY_BOUND_MS), left(SPAWN_WAIT_MS));
  const text = errors.join("").trim().replace(/\s+/g, " ");
  if (code === 0) {
    for (const line of errors.join("").split("\n")) if (line.trim() !== "") note(line);
    return null;
  }
  return text === "" ? `squeal start exited ${code}` : text;
}
