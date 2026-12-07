import {
  chmodSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { execCommand } from "../../src/cli/exec.js";
import { HOLD_NOT_STARTED } from "../../src/cli/hold-life.js";
import type { PermitDeps } from "../../src/cli/local-permit.js";
import { pidNamespace } from "../../src/core/delivery/harness-process.js";
import { holderGone } from "../../src/core/scheduler/command-hold.js";
import { capture, execWorld, fakeSsh, remoteOutcome, standIn } from "./exec-fixture.js";

/*
 * Row 030-04 (spec 030 D1, D2, D3.4): `squeal exec` runs the command where
 * the worktree's pool stack places it. On the remote it takes no host
 * permit, runs in the remote tree with the install's `PATH` first, ends the
 * daemon's busy lane (`exec-end`) before its hold, and exits with the
 * command's code. With no daemon to place it, the stack's `whenLost` runs
 * it here or refuses it, naming `squeal hold`.
 */

/** A host pool that must not be asked: a remote command takes no local permit (D2.2). */
function untouched(): { readonly deps: PermitDeps; readonly calls: () => number } {
  let calls = 0;
  return {
    deps: {
      acquire: async () => {
        calls += 1;
        throw new Error("a remote squeal exec asked for a host permit");
      },
    },
    calls: () => calls,
  };
}

/** A remote tree here: `<dir>/tree/root`, and a bin directory with `squeal-exec-probe`. */
function remoteTree(dir: string): { readonly treeRoot: string; readonly envPath: string } {
  const treeRoot = join(dir, "tree", "root");
  const bin = join(dir, "remote-bin");
  mkdirSync(treeRoot, { recursive: true });
  mkdirSync(bin);
  writeFileSync(join(bin, "squeal-exec-probe"), "#!/bin/sh\necho remote-probe\n");
  chmodSync(join(bin, "squeal-exec-probe"), 0o755);
  return { treeRoot, envPath: bin };
}

describe("squeal exec (row 030-04)", { timeout: 30_000 }, () => {
  it("runs on the remote: no host permit, PATH from envPath, in the tree, exec-end before the hold ends, its code", async () => {
    const w = execWorld();
    w.remote();
    const ssh = fakeSsh(w.dir);
    const { treeRoot, envPath } = remoteTree(w.dir);
    const daemon = standIn(remoteOutcome(ssh.path, treeRoot, envPath), w.holds);
    const permits = untouched();
    const { io, err } = capture(w.root, w.env);
    const script = "squeal-exec-probe > seen.txt; pwd >> seen.txt; exit 7";

    const code = await execCommand(["--", "sh", "-c", script], io, {
      ask: daemon.ask,
      permits: permits.deps,
    });

    expect(code).toBe(7);
    expect(permits.calls()).toBe(0);
    expect(readFileSync(join(treeRoot, "seen.txt"), "utf8")).toBe(`remote-probe\n${treeRoot}\n`);
    expect(daemon.asked).toEqual(["hold", "exec-begin", "exec-begin-status", "exec-end", "resume"]);
    expect(daemon.atEnd()).toBe(1);
    expect(w.holds()).toEqual([]);
    expect(err()).toMatch(
      /^squeal exec: running `sh -c .*` on remote machine cmd:box-1, pool lan-1 \(Node v24\.1\.0, linux\); validation is on hold at most until \d\d:\d\d:\d\d \(3 h\); output is not recorded; Squeal's stored results are unchanged\n$/,
    );
    const args = ssh.log();
    expect(args.slice(1, 7)).toEqual([
      "-T",
      "-o",
      "BatchMode=yes",
      "-o",
      "ControlPath=/tmp/sq-test.sock",
      "build-box",
    ]);
  });

  it("forwards SIGTERM to the remote command's group and exits 143", async () => {
    const w = execWorld();
    w.remote();
    const ssh = fakeSsh(w.dir);
    const { treeRoot, envPath } = remoteTree(w.dir);
    const daemon = standIn(remoteOutcome(ssh.path, treeRoot, envPath), w.holds);
    const { io } = capture(w.root, w.env);

    const exit = execCommand(["--", "sleep", "30"], io, {
      ask: daemon.ask,
      permits: untouched().deps,
    });
    const tmp = join(treeRoot, "..", "tmp");
    await expect
      .poll(() => existsSync(tmp) && readdirSync(tmp).length > 0, { timeout: 10_000 })
      .toBe(true);
    process.emit("SIGTERM", "SIGTERM");

    expect(await exit).toBe(143);
    expect(daemon.asked.at(-2)).toBe("exec-end");
    expect(w.holds()).toEqual([]);
  });

  it("runs here with a host permit when the daemon says local, recording placement local", async () => {
    const w = execWorld();
    w.remote();
    const daemon = standIn({ placement: "local", reason: "the local pool took it" }, w.holds);
    const { io, err } = capture(w.root, w.env);
    const exit = execCommand(["--", "sh", "-c", "sleep 0.5; exit 4"], io, {
      ask: daemon.ask,
      permits: w.permits(),
    });
    await expect.poll(() => w.holds()[0]?.placement ?? null).toBe("local");
    expect(await exit).toBe(4);
    expect(err()).toContain(
      "running `sh -c sleep 0.5; exit 4` here (the local pool took it) with host permit 1 of 2",
    );
    expect(daemon.asked).toEqual(["hold", "exec-begin", "exec-begin-status", "resume"]);
    expect(w.holds()).toEqual([]);
  });

  it("refuses a command the daemon refuses: exit 125 naming squeal hold, hold removed, nothing run", async () => {
    const w = execWorld();
    w.remote("not-run");
    const daemon = standIn({ placement: "refused", reason: "pool lan-1 is full" }, w.holds);
    const { io, err } = capture(w.root, w.env);
    const code = await execCommand(["--", "touch", join(w.dir, "ran")], io, {
      ask: daemon.ask,
      permits: untouched().deps,
    });
    expect(code).toBe(HOLD_NOT_STARTED);
    expect(err()).toContain("did not start: pool lan-1 is full; run `squeal hold -- touch");
    expect(existsSync(join(w.dir, "ran"))).toBe(false);
    expect(w.holds()).toEqual([]);
  });

  it("with no daemon and whenLost local, runs here with a permit and says why", async () => {
    const w = execWorld();
    w.remote("local");
    const { io, err } = capture(w.root, w.env);
    const exit = execCommand(["--", "sh", "-c", "sleep 0.5; exit 3"], io, {
      ask: async () => null,
      permits: w.permits(),
    });
    await expect.poll(() => w.holds()[0]?.placement ?? null).toBe("local");
    expect(await exit).toBe(3);
    expect(err()).toContain(
      "here (not on the remote: no Squeal daemon serves this worktree) with host permit 1 of 2",
    );
    expect(w.holds()).toEqual([]);
  });

  it("with no daemon and whenLost not-run, exits 125 naming the daemon and squeal hold", async () => {
    const w = execWorld();
    w.remote("not-run");
    const { io, err } = capture(w.root, w.env);
    const code = await execCommand(["--", "touch", join(w.dir, "ran")], io, {
      ask: async () => null,
      permits: untouched().deps,
    });
    expect(code).toBe(HOLD_NOT_STARTED);
    expect(err()).toContain(
      'did not start: no Squeal daemon serves this worktree, and the remote stack\'s whenLost is "not-run"; run `squeal hold -- touch',
    );
    expect(existsSync(join(w.dir, "ran"))).toBe(false);
    expect(w.holds()).toEqual([]);
  });

  it("treats a daemon that does not answer as none: no bypass to the remote", async () => {
    const w = execWorld();
    w.remote("not-run");
    const { io, err } = capture(w.root, w.env);
    const silent = async () => {
      throw new Error("timed out after 2000 ms");
    };
    const code = await execCommand(["--", "true"], io, { ask: silent, permits: untouched().deps });
    expect(code).toBe(HOLD_NOT_STARTED);
    expect(err()).toContain("its daemon did not take the hold (Error: timed out after 2000 ms)");
    expect(w.holds()).toEqual([]);
  });

  it("runs here as squeal hold does without a remote pool, never asking exec-begin", async () => {
    const w = execWorld();
    const daemon = standIn(null, w.holds);
    const { io, err } = capture(w.root, w.env);
    const exit = execCommand(["--", "sh", "-c", "sleep 0.5"], io, {
      ask: daemon.ask,
      permits: w.permits(),
    });
    await expect.poll(() => w.holds()[0]?.placement ?? null).toBe("local");
    expect(await exit).toBe(0);
    expect(err()).toContain("here (no remote pool is configured for this repository)");
    expect(daemon.asked).toEqual(["hold", "resume"]);
  });

  it("records the SSH child on the hold so wrapper-only death keeps the hold live (review 0.1.777 B1)", async () => {
    const w = execWorld();
    w.remote();
    const { treeRoot, envPath } = remoteTree(w.dir);
    const gate = join(w.dir, "release-ssh");
    const ssh = join(w.dir, "fake-ssh-wait");
    writeFileSync(
      ssh,
      `#!/bin/sh
while [ ! -f '${gate}' ]; do sleep 0.05; done
exit 0
`,
    );
    chmodSync(ssh, 0o755);
    const daemon = standIn(remoteOutcome(ssh, treeRoot, envPath), w.holds);
    const { io } = capture(w.root, w.env);
    const running = execCommand(["--", "npm", "run", "build"], io, {
      ask: daemon.ask,
      permits: untouched().deps,
    });
    const ns = pidNamespace();
    try {
      await expect.poll(() => w.holds()[0]?.child ?? null, { timeout: 5_000 }).not.toBeNull();
      const entry = w.holds()[0];
      expect(entry?.child).not.toBeNull();
      if (ns !== null && entry?.child) {
        const deadWrapper = {
          pid: 2_000_000_000,
          startTime: 1,
          pidNamespace: entry.child.pidNamespace,
        };
        expect(holderGone({ ...entry, wrapper: deadWrapper }, ns)).toBe(false);
      }
    } finally {
      writeFileSync(gate, "go\n");
    }
    expect(await running).toBe(0);
    expect(w.holds()).toEqual([]);
  });

  it("refuses a usage without a command", async () => {
    const w = execWorld();
    const { io, err } = capture(w.root, w.env);
    expect(await execCommand([], io)).toBe(2);
    expect(err()).toContain("usage: squeal exec [--max <duration>] -- <command> [args...]");
  });
});
