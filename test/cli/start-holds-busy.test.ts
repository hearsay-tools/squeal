import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CliIo } from "../../src/cli/main.js";
import { startCommand } from "../../src/cli/start.js";
import { STOP_BOUNDS } from "../../src/cli/stop.js";
import { socketPathFor } from "../../src/core/daemon/paths.js";
import { squealVersion } from "../../src/core/daemon/version.js";
import { worktreeIdFor } from "../../src/core/fs/git-layout.js";
import { processIdentity } from "../../src/core/scheduler/command-hold.js";
import {
  addCommandHold,
  type CommandHoldEntry,
  readCommandHolds,
} from "../../src/core/scheduler/hold-rows.js";
import { isStoreOpenFailure, openStore } from "../../src/core/store/open.js";
import { storePaths } from "../../src/core/store/paths.js";
import type { AbsolutePath } from "../../src/core/types/common.js";
import type { Store } from "../../src/core/types/store.js";
import { git } from "../hash/git-repo.js";
import { liveProcess } from "../scheduler/command-hold-fixture.js";
import { holdLock, type LockHolder } from "../status/hold-lock.js";
import { busyClause, line } from "./busy-lines.js";
import { closeFakeDaemons, fakeDaemon } from "./fake-daemon.js";

/*
 * Row 011-497 (#371; spec 011 C9 *Hold command*, spec 030 D7.3, spec 021
 * D1): `squeal start` reads the worktree's command holds through a
 * read-only connection first and takes the store's write lock only when one
 * needs removing. Beside another process holding `BEGIN IMMEDIATE`, start
 * with no hold, or a live remote `exec` hold only, proceeds at once; with a
 * local hold it waits for the lock within its bound, and past it exits 1,
 * names the holder, keeps the hold and starts nothing.
 */

const named = vi.hoisted(() => ({ pid: 0 }));
vi.mock("../../src/core/store/lock-holders.js", async (original) => {
  const real = await original<typeof import("../../src/core/store/lock-holders.js")>();
  const stand = () => [{ pid: named.pid, command: "the test's lock holder", waiting: false }];
  return { ...real, lockHolders: (database: string) => real.lockHolders(database) ?? stand() };
});

const saved = { ...process.env };
let dir: string;
const stores: Store[] = [];
const holders: LockHolder[] = [];

beforeEach(() => {
  dir = realpathSync(mkdtempSync("/tmp/sq-"));
  // Its own runtime dir, so no daemon of this host answers; a daemon `start` spawned would fail.
  process.env.XDG_RUNTIME_DIR = dir;
  process.env.SQUEAL_CLI = join(dir, "no-such-cli.mjs");
});

afterEach(async () => {
  for (const holder of holders.splice(0)) {
    holder.child.kill();
    await holder.released;
  }
  for (const store of stores.splice(0)) store.close();
  closeFakeDaemons();
  rmSync(dir, { recursive: true, force: true });
  process.env = { ...saved };
});

/** A checkout with a store, and the command holds of its worktree. */
function checkout() {
  const root = join(dir, "repo") as AbsolutePath;
  mkdirSync(root);
  git(root, ["init", "-q"]);
  writeFileSync(join(root, "a.txt"), "a\n");
  git(root, ["add", "a.txt"]);
  git(root, ["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", "a"]);
  const commonDir = join(root, ".git") as AbsolutePath;
  const store = openStore(commonDir);
  if (isStoreOpenFailure(store)) throw new Error("no store");
  stores.push(store);
  const id = worktreeIdFor(root);
  const add = (entry: CommandHoldEntry) => addCommandHold(store, id, entry);
  const holds = () => readCommandHolds(store, id).map((entry) => entry.token);
  return { root, database: storePaths(commonDir).database, add, holds };
}

/** An entry held by `child` for ten minutes, with the test process as its wrapper. */
function entry(
  token: string,
  child: CommandHoldEntry["child"],
  placed: Pick<CommandHoldEntry, "placement" | "remoteMachineId">,
): CommandHoldEntry {
  const since = Date.now();
  const wrapper = processIdentity(process.pid);
  return { token, since, until: since + 600_000, command: "pnpm test", wrapper, child, ...placed };
}

/** A second process that holds the store's write lock for `holdMs`. */
async function holding(database: string, holdMs: number): Promise<LockHolder> {
  const holder = await holdLock(database, "immediate", holdMs);
  holders.push(holder);
  named.pid = holder.child.pid ?? 0;
  return holder;
}

/*
 * Review wave-157 B1: no case reads the clock. A write past the bound exits
 * 1, so `code: 0` beside a lock held for the whole call proves start took no
 * write lock; in the case that waits, the lock is shown held as start begins.
 */
async function start(cwd: string, busyMs?: number) {
  let stdout = "";
  let stderr = "";
  const io: CliIo = {
    stdout: (text) => {
      stdout += text;
    },
    stderr: (text) => {
      stderr += text;
    },
    cwd,
    env: {},
  };
  const code = await startCommand([], io, STOP_BOUNDS, busyMs);
  return { code, stdout, stderr };
}

/** Whether another connection holds the store's write lock now: a write attempt that does not wait is refused. */
function writeLockHeld(database: string): boolean {
  const probe = new DatabaseSync(database);
  try {
    probe.exec("PRAGMA busy_timeout = 0");
    probe.exec("BEGIN IMMEDIATE");
    probe.exec("ROLLBACK");
    return false;
  } catch {
    return true;
  } finally {
    probe.close();
  }
}

/** A stand-in daemon at the worktree's socket, which answers `ping` as ready. */
function daemonAt(root: AbsolutePath) {
  const ping = {
    ok: true,
    type: "ping",
    pid: process.pid,
    worktreeId: worktreeIdFor(root),
    root,
    squealVersion: squealVersion(),
    phase: "ready",
    startedAt: 1,
  };
  return fakeDaemon(socketPathFor(worktreeIdFor(root)), { ping: [ping] });
}

describe("`squeal start` reads command holds before it writes (row 011-497, #371)", {
  timeout: 30_000,
}, () => {
  it("with no command hold proceeds at once beside a held write lock", async () => {
    const { root, database, holds } = checkout();
    const seen = await daemonAt(root);
    await holding(database, 30_000);

    const out = await start(root, 5_000);

    expect(out).toMatchObject({ code: 0, stderr: "" });
    expect(out.stdout).toMatch(/^Squeal daemon (alive|answered) for /);
    expect(seen).toContain("ping");
    expect(holds()).toEqual([]);
  });

  it("keeps a live remote exec hold and says so, with no write", async () => {
    const { root, database, add, holds } = checkout();
    const live = await liveProcess();
    add(entry("remote-1", live.identity, { placement: "remote", remoteMachineId: "cmd:box-1" }));
    await daemonAt(root);
    await holding(database, 30_000);

    const out = await start(root, 5_000);

    expect(out).toMatchObject({ code: 0, stderr: "" });
    expect(out.stdout).toMatch(
      line(
        `Kept the hold for \`pnpm test\` (pid ${live.identity.pid}): it runs on remote machine cmd:box-1; ` +
          "validation resumes when it exits",
      ),
    );
    expect(holds()).toEqual(["remote-1"]);
  });

  it("clears a local hold once the lock is freed within the bound", async () => {
    const { root, database, add, holds } = checkout();
    const live = await liveProcess();
    add(entry("local-1", live.identity, { placement: "local" }));
    await daemonAt(root);
    await holding(database, 3_000);

    // The holder frees the lock on its own timer: start's busy waits block this event loop.
    expect(writeLockHeld(database)).toBe(true);
    const out = await start(root);

    expect(out).toMatchObject({ code: 0, stderr: "" });
    expect(out.stdout).toMatch(
      line(`Ended the hold for \`pnpm test\` (pid ${live.identity.pid}); the command still runs`),
    );
    expect(holds()).toEqual([]);
  });

  it("exits 1 past the bound with a local hold, names the holder, keeps it and starts nothing", async () => {
    const { root, database, add, holds } = checkout();
    const live = await liveProcess();
    add(entry("local-1", live.identity, { placement: "local" }));
    const seen = await daemonAt(root);
    const holder = await holding(database, 30_000);

    const out = await start(root, 400);

    expect(out).toMatchObject({ code: 1, stdout: "" });
    expect(out.stderr).toMatch(
      line(
        `squeal: could not end the command holds: ${busyClause(holder.child.pid)}; ` +
          "nothing started: run `squeal start` again",
      ),
    );
    expect(holds()).toEqual(["local-1"]);
    expect(seen).toEqual([]);
  });
});
