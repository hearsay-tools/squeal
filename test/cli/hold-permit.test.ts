import { randomUUID } from "node:crypto";
import { existsSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { remoteArgs } from "../../src/cli/exec-ssh.js";
import { endCommandHolds, holdCommand } from "../../src/cli/hold.js";
import { HOLD_NOT_STARTED } from "../../src/cli/hold-life.js";
import { blockerText } from "../../src/cli/local-permit.js";
import { acquireExecPermit } from "../../src/core/capacity/exec-permit.js";
import { worktreeIdFor } from "../../src/core/fs/git-layout.js";
import { processIdentity } from "../../src/core/scheduler/command-hold.js";
import { addCommandHold } from "../../src/core/scheduler/hold-rows.js";
import type { AbsolutePath, WorktreeId } from "../../src/core/types/common.js";
import { liveProcess } from "../scheduler/command-hold-fixture.js";
import { capture, execWorld, standIn } from "./exec-fixture.js";

/*
 * Row 030-04 (spec 030 D5, D3.4, D7.3): `squeal hold` always runs here and
 * takes 1 host permit, even beside a remote pool; a permit wait past its
 * bound removes the hold, names the holders and exits 125. `ssh` gets `-t`
 * only for a terminal. `squeal start` keeps a live remote `exec` hold.
 */

describe("squeal hold's host permit (row 030-04)", { timeout: 30_000 }, () => {
  it("stays here with 1 permit and placement local beside a remote pool, never asking exec-begin", async () => {
    const w = execWorld();
    w.remote();
    const daemon = standIn(null, w.holds);
    const { io } = capture(w.root, w.env);
    const permits = w.permits(2);
    const exit = holdCommand(["--", "sh", "-c", "sleep 0.5; exit 6"], io, {
      ask: daemon.ask,
      permits,
    });
    const pool = permits.dir as string;
    const marks = () =>
      existsSync(pool) ? readdirSync(pool).filter((f) => f.startsWith("pool.mark.exec.")) : [];
    await expect.poll(() => w.holds()[0]?.child ?? null).not.toBeNull();
    expect(w.holds()[0]?.placement).toBe("local");
    expect(marks()).toHaveLength(1);
    expect(await exit).toBe(6);
    expect(marks()).toEqual([]);
    expect(daemon.asked).toEqual(["hold", "resume"]);
  });

  it("past the permit wait removes the hold, names the holder and exits 125 without running", async () => {
    const w = execWorld();
    const permits = w.permits(1, { waitMs: 300, pollMs: 50, statusEveryMs: 60_000 });
    const other = await acquireExecPermit({
      dir: permits.dir as AbsolutePath,
      token: randomUUID(),
      worktreeId: "0123456789abcdef" as WorktreeId,
      command: "pnpm test",
      hostSlots: 1,
      cores: null,
    });
    if (other.kind !== "granted") throw new Error("the first permit was refused");
    try {
      const daemon = standIn(null, w.holds);
      const { io, err } = capture(w.root, w.env);
      const ran = join(w.dir, "ran");
      expect(await holdCommand(["--", "touch", ran], io, { ask: daemon.ask, permits })).toBe(
        HOLD_NOT_STARTED,
      );
      expect(existsSync(ran)).toBe(false);
      expect(w.holds()).toEqual([]);
      expect(daemon.asked).toEqual(["hold", "resume"]);
      expect(err()).toMatch(
        /squeal hold: nothing is on hold and `touch .*ran` did not start: no host permit came free in 0 s \(1 of 1 cores marked busy\); held by command `pnpm test` \(pid \d+, permit 0, 1 cores\)\n$/,
      );
    } finally {
      other.permit.release();
    }
  });

  it("prints the waiting status line deterministically when a permit is initially busy (review 0.1.777 S1)", async () => {
    const w = execWorld();
    const daemon = standIn(null, w.holds);
    const { io, err } = capture(w.root, w.env);
    const blockers = [
      {
        id: "exec.1111222233334444",
        grant: 1,
        cores: 1,
        exec: {
          pid: 4242,
          permitIndex: 0,
          worktreeId: "0123456789abcdef" as WorktreeId,
          command: "pnpm test",
        },
      },
    ];
    const permits = w.permits(1, {
      acquire: async (opts) => {
        opts.onWait?.({ markedCores: 1, hostSlots: 1, waitedMs: 0, waitMs: 120_000, blockers });
        return {
          kind: "refused",
          reason: "timeout",
          markedCores: 1,
          hostSlots: 1,
          waitedMs: 120_000,
          waitMs: 120_000,
          blockers,
        };
      },
    });
    expect(await holdCommand(["--", "true"], io, { ask: daemon.ask, permits })).toBe(
      HOLD_NOT_STARTED,
    );
    expect(err()).toContain(
      "squeal hold: waiting for a host permit: 1 of 1 cores marked busy; waited 0 s of 120 s; held by command `pnpm test` (pid 4242, permit 0, 1 cores)\n",
    );
    expect(err()).toContain(
      "squeal hold: nothing is on hold and `true` did not start: no host permit came free in 120 s (1 of 1 cores marked busy); held by command `pnpm test` (pid 4242, permit 0, 1 cores)\n",
    );
  });

  it("refuses with 125 and removes the hold when the pool cannot be used at all", async () => {
    const w = execWorld();
    const daemon = standIn(null, w.holds);
    const { io, err } = capture(w.root, w.env);
    const broken = w.permits(2, {
      acquire: async () => {
        throw new Error("capacity pool directory is not private");
      },
    });
    const ran = join(w.dir, "ran");
    expect(await holdCommand(["--", "touch", ran], io, { ask: daemon.ask, permits: broken })).toBe(
      HOLD_NOT_STARTED,
    );
    expect(existsSync(ran)).toBe(false);
    expect(w.holds()).toEqual([]);
    expect(err()).toContain(
      "did not start: could not take a host permit: capacity pool directory is not private\n",
    );
  });

  it("names each kind of holder: a command, a daemon, a lock whose mark expired, an unknown lock", () => {
    const tree = "fedcba9876543210" as WorktreeId;
    expect(
      blockerText({
        id: "exec.1",
        grant: 1,
        cores: 3,
        exec: { pid: 41, permitIndex: 2, worktreeId: tree, command: "pnpm test" },
      }),
    ).toBe("command `pnpm test` (pid 41, permit 2, 3 cores)");
    expect(blockerText({ id: tree, grant: 2, cores: 5 })).toBe(
      `daemon of worktree ${tree} (5 cores, 2 permits)`,
    );
    expect(
      blockerText({
        id: tree,
        grant: 1,
        lock: { file: "pool.3.lock", permitIndex: 3, pid: 77, worktreeId: tree, since: 1 },
      }),
    ).toBe(`pool.3.lock (pid 77, worktree ${tree}, no fresh mark)`);
    expect(
      blockerText({
        id: "unknown:pool.4.lock",
        grant: 1,
        lock: { file: "pool.4.lock", permitIndex: 4, unknown: true },
      }),
    ).toBe("pool.4.lock (holder unknown)");
  });
});

describe("remote ssh arguments (row 030-04, D3.4)", () => {
  const command = {
    ssh: { destination: "box", args: ["-p", "2222"] },
    treeRoot: "/srv/t/root",
    envPath: "/srv/node/bin",
    token: "t1",
    command: ["pnpm", "exec", "vitest", "run", "a b.test.ts"],
  };

  it("passes -t only when stdin is a terminal", () => {
    expect(remoteArgs({ ...command, tty: true })[0]).toBe("-t");
    expect(remoteArgs({ ...command, tty: false })[0]).toBe("-T");
  });

  it("runs the quoted command in the tree with envPath first on PATH", () => {
    const args = remoteArgs({ ...command, tty: false });
    expect(args.slice(1, 6)).toEqual(["-o", "BatchMode=yes", "-p", "2222", "box"]);
    const line = args.at(-1) ?? "";
    expect(line.startsWith("exec sh -c ")).toBe(true);
    expect(line).toContain("cd /srv/t/root || exit 126");
    expect(line).toContain('PATH=/srv/node/bin:"$PATH"; export PATH');
    expect(line).toContain("pnpm exec vitest run '\\''a b.test.ts'\\''");
  });
});

describe("squeal start beside a remote exec (row 030-04, D7.3)", () => {
  it("keeps a live remote exec hold and says so; ends the local one", async () => {
    const w = execWorld();
    const live = await liveProcess();
    const id = worktreeIdFor(w.root as AbsolutePath);
    const since = Date.now();
    const base = { since, until: since + 600_000, wrapper: processIdentity(process.pid) };
    addCommandHold(w.store, id, {
      ...base,
      token: "remote-1",
      command: "pnpm test",
      child: live.identity,
      placement: "remote",
      remoteMachineId: "cmd:box-1",
    });
    addCommandHold(w.store, id, {
      ...base,
      token: "local-1",
      command: "npm run gate",
      child: live.identity,
      placement: "local",
    });

    expect(await endCommandHolds(w.root as AbsolutePath)).toEqual([
      `Ended the hold for \`npm run gate\` (pid ${live.identity.pid}); the command still runs\n`,
      `Kept the hold for \`pnpm test\` (pid ${live.identity.pid}): it runs on remote machine cmd:box-1; validation resumes when it exits\n`,
    ]);
    expect(w.holds().map((e) => e.token)).toEqual(["remote-1"]);
  });

  it("ends a remote exec hold whose holder is gone", async () => {
    const w = execWorld();
    const live = await liveProcess();
    await live.end();
    const id = worktreeIdFor(w.root as AbsolutePath);
    const since = Date.now();
    addCommandHold(w.store, id, {
      token: "remote-gone",
      since,
      until: since + 600_000,
      command: "pnpm test",
      wrapper: live.identity,
      child: live.identity,
      placement: "remote",
      remoteMachineId: "cmd:box-1",
    });
    expect(await endCommandHolds(w.root as AbsolutePath)).toEqual([]);
    expect(w.holds()).toEqual([]);
  });
});
