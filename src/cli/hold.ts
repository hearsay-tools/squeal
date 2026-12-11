import { pidNamespace } from "../core/delivery/harness-process.js";
import { resolveCommonDir, worktreeIdFor } from "../core/fs/git-layout.js";
import { boundText, holderGone, holdName } from "../core/scheduler/command-hold.js";
import {
  type ClearedCommandHolds,
  type CommandHoldEntry,
  clearLocalCommandHolds,
  commandHoldMetaKey,
  parseCommandHolds,
  splitLocalCommandHolds,
} from "../core/scheduler/hold-rows.js";
import { openReadOnly } from "../core/store/open.js";
import { storePaths } from "../core/store/paths.js";
import { SCHEMA_VERSION } from "../core/store/schema.js";
import type { AbsolutePath } from "../core/types/common.js";
import {
  daemonHoldText,
  HOLD_WAIT_MS,
  type HoldDeps,
  holdDaemon,
  openHold,
  parseHeld,
  untilText,
  withStore,
} from "./hold-life.js";
import { runHeldHere } from "./local-permit.js";
import type { CliIo } from "./main.js";
import type { NotWritten } from "./store-writes.js";

/*
 * Row 011-74 (spec 011 C9 as amended 2026-10-21, *Hold command*;
 * `tasks/011-61/design.md` R3): `squeal hold [--max <duration>] -- <command>
 * [args...]` holds the worktree's validation for the life of the command, so
 * a long manual gate does not share the host with Squeal's runs.
 *
 * Spec 030 D1, D5 (row 030-04): it always runs here, after 1 permit of the
 * host pool (`local-permit.ts`); `squeal exec` shares its lifecycle
 * (`hold-life.ts`) and follows the worktree's pool stack instead.
 */

const USAGE = "usage: squeal hold [--max <duration>] -- <command> [args...]\n";

/**
 * Adds the entry (placement `local`), asks the daemon to hold and waits at
 * most `HOLD_WAIT_MS` for the tiers it cancels, takes a host permit, runs
 * the command with the inherited stdio, and removes the entry when it
 * exits; the last removal asks the daemon to resume. Exits with the
 * command's code, `128 + n` for signal `n`, 127 or 126 when it cannot
 * start, 2 on a usage error. Without a store, or with one it cannot open,
 * it runs the command and says that nothing is on hold. Spec 021 D1
 * (#162): each write asks a busy store again until the bound; an entry the
 * store refused starts no command and exits `HOLD_NOT_STARTED`, as does a
 * permit wait past its bound (spec 030 D5.4).
 */
export async function holdCommand(
  args: readonly string[],
  io: CliIo,
  deps: HoldDeps = {},
): Promise<number> {
  const parsed = parseHeld(args);
  if (typeof parsed === "string") {
    io.stderr(`squeal hold: ${parsed}\n${USAGE}`);
    return 2;
  }
  const opened = await openHold("hold", parsed, io, deps, "local");
  if ("refused" in opened) return opened.refused;
  const { session } = opened;
  if ("none" in opened) io.stderr(`squeal: nothing is on hold: ${opened.none}\n`);
  else if (session.held !== null) {
    const told = await holdDaemon(session, deps.holdWaitMs ?? HOLD_WAIT_MS);
    io.stderr(
      `squeal: validation of ${session.root} is on hold until \`${session.held.command}\` exits, at most ` +
        `${untilText(session.held, boundText)}; edits are recorded and not run${daemonHoldText(told)}\n`,
    );
  }
  return runHeldHere(session, deps.permits, () => {});
}

/**
 * `squeal start` (row 011-74, 011 C9; spec 030 D7.3): removes every command
 * hold of the worktree at `root`, as it clears a stopped mark, but a remote
 * `squeal exec` whose holder still runs: its hold stays until `exec-end`, so
 * no test runs in the remote tree the command uses. Returns a line for each
 * removed hold whose command still runs and for each kept one.
 *
 * Row 011-497 (#371): the holds are read first through a read-only
 * connection, as `clearStoppedMark` reads a legacy mark (row 021-39), and
 * the store's write lock is taken only when one would be removed; the write
 * reads them again inside its transaction, so it decides a hold added since.
 */
export async function endCommandHolds(
  root: AbsolutePath,
  busyBoundMs?: number,
): Promise<string[] | NotWritten> {
  const namespace = pidNamespace();
  const now = Date.now();
  const ended = (entry: CommandHoldEntry) => holderGone(entry, namespace) || entry.until <= now;
  const read = readHolds(root);
  if (read === "none") return [];
  const unwritten = read === null ? null : splitLocalCommandHolds(read, ended);
  if (unwritten !== null && unwritten.cleared.length === 0) return holdLines(unwritten, namespace);
  const done = await withStore(root, (store, id) => clearLocalCommandHolds(store, id, ended), {
    boundMs: busyBoundMs,
  });
  if ("not" in done) return done.not === "none" ? [] : done;
  return holdLines(done.wrote, namespace);
}

/**
 * The command holds of the worktree at `root`, read without a write lock:
 * `"none"` with no store, `null` when it cannot be read that way.
 */
function readHolds(root: AbsolutePath): CommandHoldEntry[] | "none" | null {
  const commonDir = resolveCommonDir(root);
  if (commonDir === null) return "none";
  const db = openReadOnly(storePaths(commonDir).database, SCHEMA_VERSION);
  if (db === "missing") return "none";
  if (db === null) return null;
  try {
    const row = db
      .prepare("SELECT value FROM meta WHERE key = ?")
      .get(commandHoldMetaKey(worktreeIdFor(root)));
    return parseCommandHolds(typeof row?.value === "string" ? row.value : null);
  } catch {
    return null;
  } finally {
    db.close();
  }
}

/** A line for each removed hold whose command still runs and for each kept one. */
function holdLines(
  { cleared, kept }: ClearedCommandHolds,
  namespace: ReturnType<typeof pidNamespace>,
): string[] {
  return [
    ...cleared
      .filter((entry) => !holderGone(entry, namespace))
      .map((entry) => `Ended the hold for ${holdName(entry)}; the command still runs\n`),
    ...kept.map(
      (entry) =>
        `Kept the hold for ${holdName(entry)}: it runs on remote machine ${entry.remoteMachineId ?? "(unrecorded)"}; ` +
        "validation resumes when it exits\n",
    ),
  ];
}
