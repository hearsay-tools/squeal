import { execFileSync } from "node:child_process";
import {
  chmodSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  writeFileSync,
} from "node:fs";
import { dirname, join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { onTestFinished } from "vitest";
import { heldPoolPermits } from "../../src/core/capacity/pool-holders.js";
import type { PsSnapshot } from "../../src/core/ps/shape.js";
import type { CommandHoldEntry } from "../../src/core/scheduler/hold-rows.js";
import { readCommandHolds } from "../../src/core/scheduler/hold-rows.js";
import { slowSlotDir } from "../../src/core/slow/slot.js";
import { storePaths } from "../../src/core/store/paths.js";
import type { AbsolutePath } from "../../src/core/types/common.js";
import {
  type DaemonSuite,
  type FixtureRepo,
  type SpawnedProcess,
  spawnCli,
  waitFor,
  withStore,
} from "../daemon/helpers.js";
import { type Sshd, startSshd } from "./remote-sshd.js";
import { type RemoteWorld, remoteFixture } from "./spec-026-remote-fixture.js";

/*
 * Spec 030 row 030-07: what the `squeal exec` end-to-end tests share. A
 * remote world is the spec 026 fixture (`remoteFixture`) whose lane is the
 * `ssh` provider on a real non-root loopback `sshd` (`startSshd`): its
 * logins run in the world's remote HOME, the daemon's shared connection and
 * the command's own `ssh` both reach it, and a stopped `sshd` is a machine
 * gone. A local world is a fixture with no remote pool. Both keep the
 * user's config, host pool and state in the fixture's runtime directory.
 */

/** The connect-time disk check, at a limit no sandbox disk reaches (as spec 026's lifecycle case). */
const DISK = { maxWriteMs: 5_000, onSlowDisk: "warn" } as const;

/** The remote world's cache, relative to its HOME. */
export const CACHE = ".squeal-remote";

/** The program in the remote install's own bin directory, on no login's `PATH`. */
export const PROBE = "squeal-exec-probe";

export interface SshdWorld extends RemoteWorld {
  readonly sshd: Sshd;
  /** The remote install's own bin directory: the remote Node puts it first on its `PATH`. */
  readonly installBin: string;
  /** The `ssh` argument lists the daemon and CLI ran, oldest first, one string each. */
  sshCalls(): string[];
  /** Writes `remote.json`: an `ssh` lane on the loopback `sshd`, with `entry`. */
  lane(entry?: Record<string, unknown>): void;
}

/** A remote fixture whose `ssh` lane is a real loopback `sshd`, `whenLost: "not-run"` unless `entry` says. */
export async function sshdWorld(
  suite: DaemonSuite,
  entry: Record<string, unknown> = {},
  files: Record<string, string> = {},
): Promise<SshdWorld> {
  const world = remoteFixture(suite, {}, files);
  const { repo } = world;
  const sshd = await startSshd(join(repo.runtimeDir, "sshd"), world.home);
  onTestFinished(() => sshd.stop());
  const log = join(repo.runtimeDir, "ssh.log");
  const bin = join(repo.runtimeDir, "ssh-bin");
  mkdirSync(bin, { recursive: true });
  writeFileSync(log, "");
  writeFileSync(
    join(bin, "ssh"),
    `#!/bin/sh\nprintf '%s\\n' "$*" >> ${JSON.stringify(log)}\nexec ${JSON.stringify(join(sshd.bin, "ssh"))} "$@"\n`,
  );
  chmodSync(join(bin, "ssh"), 0o755);
  // The real `ssh` (to this `sshd` only, each call logged) goes before the spec 026 fake one.
  Object.assign(repo.env, { PATH: `${bin}:${repo.env.PATH ?? ""}` });
  const { node, installBin } = remoteNode(join(world.home, "install"));
  const lane = (more: Record<string, unknown> = {}) =>
    world.remote({
      provider: "ssh",
      providerConfig: {
        target: "127.0.0.1",
        args: [
          ...["-p", String(sshd.port), "-i", sshd.key],
          ...["-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=/dev/null"],
          ...["-o", "LogLevel=ERROR"],
        ],
        node,
        cache: CACHE,
      },
      lanes: "all",
      runners: "all",
      whenLost: "not-run",
      diskCheck: DISK,
      ...entry,
      ...more,
    });
  lane();
  const sshCalls = () => readFileSync(log, "utf8").split("\n").filter(Boolean);
  return { ...world, sshd, installBin, sshCalls, lane };
}

/**
 * A remote Node at `<dir>/node`: this Node, run with `<dir>/bin` first on
 * its `PATH`, as an install whose Node is on no login's `PATH` (nvm, a
 * tarball) runs. `<dir>/bin` holds `PROBE`, which prints its own path.
 */
function remoteNode(dir: string): { readonly node: string; readonly installBin: string } {
  const installBin = join(dir, "bin");
  mkdirSync(installBin, { recursive: true });
  writeFileSync(join(installBin, PROBE), '#!/bin/sh\necho "probe at $0"\n');
  chmodSync(join(installBin, PROBE), 0o755);
  const node = join(dir, "node");
  writeFileSync(
    node,
    `#!/bin/sh\nPATH=${JSON.stringify(installBin)}:"$PATH"; export PATH\nexec ${JSON.stringify(process.execPath)} "$@"\n`,
  );
  chmodSync(node, 0o755);
  return { node, installBin };
}

/** `squeal <args>` in `repo` as its own process, not awaited. */
export function cliProcess(
  suite: DaemonSuite,
  repo: FixtureRepo,
  ...args: string[]
): SpawnedProcess {
  return spawnCli(suite.cli, args, { cwd: repo.root, env: repo.env });
}

/** `squeal <args>` in `repo`: its code, stdout and stderr. */
export async function cliRun(suite: DaemonSuite, repo: FixtureRepo, ...args: string[]) {
  const run = cliProcess(suite, repo, ...args);
  const { code } = await run.exited;
  return { code, stdout: run.stdout(), stderr: run.stderr() };
}

/** The worktree's active `commandHold` entries. */
export function holdsOf(repo: FixtureRepo): CommandHoldEntry[] {
  return withStore(repo, (store) => readCommandHolds(store, repo.worktreeId as never));
}

/** `squeal ps --json` in `repo`, parsed. */
export async function psOf(suite: DaemonSuite, repo: FixtureRepo): Promise<PsSnapshot> {
  const ps = await cliRun(suite, repo, "ps", "--json");
  if (ps.code !== 0) throw new Error(`squeal ps --json exited ${ps.code}: ${ps.stderr}`);
  return JSON.parse(ps.stdout) as PsSnapshot;
}

/** Every flag `snapshot` raises on `pids`, by name, and every `foreign-permit` it raises at all. */
export function flagsOn(snapshot: PsSnapshot, pids: readonly number[]): string[] {
  const flags: string[] = [];
  for (const orphan of snapshot.orphans) {
    if (pids.includes(orphan.pid)) flags.push(...orphan.flags.map((f) => f.flag));
    else flags.push(...orphan.flags.map((f) => f.flag).filter((f) => f === "foreign-permit"));
  }
  return flags;
}

/** The user's host pool directory of `repo`'s environment. */
export function poolDir(repo: FixtureRepo): string {
  return slowSlotDir(repo.env);
}

/** The permit lock and `pool.mark.exec.*` files in `repo`'s host pool. */
export function poolLeftovers(repo: FixtureRepo): string[] {
  const dir = poolDir(repo);
  if (!existsSync(dir)) return [];
  return readdirSync(dir).filter((name) => /^pool\.\d+\.lock$|^pool\.mark\.exec\./.test(name));
}

/** Writes the user config's `capacity.hostSlots` for `repo`'s environment. */
export function hostSlots(repo: FixtureRepo, slots: number): void {
  const path = join(repo.env.XDG_CONFIG_HOME ?? "", "squeal", "config.json");
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, `${JSON.stringify({ capacity: { hostSlots: slots } })}\n`);
}

/** The remote tree's state directory: the one holding `owner.json` under the remote HOME. */
export function remoteState(home: string): string {
  const found = execFileSync("find", [join(home, CACHE), "-name", "owner.json"], {
    encoding: "utf8",
  })
    .split("\n")
    .filter(Boolean);
  if (found.length !== 1) throw new Error(`remote owner.json: ${found.join(", ") || "none"}`);
  return dirname(found[0] as string);
}

/** `owner.json` of the remote tree at `state`. */
export function ownerOf(state: string): Record<string, unknown> {
  return JSON.parse(readFileSync(join(state, "owner.json"), "utf8")) as Record<string, unknown>;
}

/** Waits until `check` holds, polling every 100 ms for at most `ms`. */
export function until(check: () => boolean, ms: number, what: string): Promise<void> {
  return waitFor(() => (check() ? true : null), ms, what).then(() => undefined);
}

/** What a validation run writes to the worktree's store: its results, runs and newest revision. */
export function storeWrites(repo: FixtureRepo): {
  readonly results: number;
  readonly runs: number;
  readonly revision: number | null;
} {
  const db = new DatabaseSync(storePaths(repo.commonDir as AbsolutePath).database, {
    readOnly: true,
  });
  try {
    const count = (sql: string) => (db.prepare(sql).get() as { n: number | null }).n;
    return {
      results: count("SELECT count(*) AS n FROM results") ?? 0,
      runs: count("SELECT count(*) AS n FROM runs") ?? 0,
      revision: count(
        `SELECT max(number) AS n FROM revisions WHERE worktree_id = '${repo.worktreeId}'`,
      ),
    };
  } finally {
    db.close();
  }
}

/** The pids holding a permit of `repo`'s host pool of `slots` now. */
export function permitHolders(repo: FixtureRepo, slots: number): number[] {
  return heldPoolPermits(poolDir(repo) as AbsolutePath, slots).map((held) =>
    held.record.kind === "holder" ? held.record.pid : -1,
  );
}

/** The `pool.mark.exec.*` files in `repo`'s host pool now. */
export function execMarks(repo: FixtureRepo): string[] {
  return poolLeftovers(repo).filter((name) => name.startsWith("pool.mark.exec."));
}
