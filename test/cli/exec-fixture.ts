import { chmodSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import type { PermitDeps } from "../../src/cli/local-permit.js";
import type { CliIo } from "../../src/cli/main.js";
import { type CommandHoldEntry, readCommandHolds } from "../../src/core/scheduler/hold-rows.js";
import type { AbsolutePath } from "../../src/core/types/common.js";
import type {
  DaemonRequest,
  DaemonResponse,
  ExecBeginOutcome,
  ExecEndOutcome,
} from "../../src/core/types/daemon.js";
import type { Store } from "../../src/core/types/store.js";
import { fakeRepo, seedStore } from "../status/helpers.js";
import { tempDir } from "../store/helpers.js";

/*
 * Row 030-04: a worktree with a store, a user config dir whose `pools.json`
 * may name a remote lane for it, a host pool of its own, a fake `ssh` that
 * runs the remote command here in a session of its own (as `sshd` does),
 * and a stand-in daemon that records its requests.
 */

export function capture(cwd: string, env: Record<string, string>) {
  let err = "";
  const io: CliIo = {
    stdout: () => {},
    stderr: (text) => {
      err += text;
    },
    cwd,
    env,
  };
  return { io, err: () => err };
}

export interface ExecWorld {
  readonly root: string;
  readonly store: Store;
  readonly env: Record<string, string>;
  readonly dir: string;
  holds(): CommandHoldEntry[];
  /** `pools.json` names a remote lane for this repository, with `whenLost`. */
  remote(whenLost?: "local" | "not-run"): void;
  /** A host pool of `hostSlots` permits in a directory of this test. */
  permits(hostSlots?: number, more?: Partial<PermitDeps>): PermitDeps;
}

export function execWorld(): ExecWorld {
  const repo = fakeRepo();
  const store = seedStore(repo);
  const dir = tempDir("squeal-exec-");
  const env = { XDG_CONFIG_HOME: join(dir, "config"), HOME: join(dir, "home") };
  return {
    root: repo.main,
    store,
    env,
    dir,
    holds: () => readCommandHolds(store, repo.mainId),
    remote(whenLost = "local") {
      mkdirSync(join(env.XDG_CONFIG_HOME, "squeal"), { recursive: true });
      const lane = { target: "build-box", whenLost };
      writeFileSync(
        join(env.XDG_CONFIG_HOME, "squeal", "pools.json"),
        JSON.stringify({ repositories: { [repo.main]: lane } }),
      );
    },
    permits: (hostSlots = 2, more = {}) => ({
      dir: join(dir, "pool") as AbsolutePath,
      hostSlots,
      cores: null,
      ...more,
    }),
  };
}

/**
 * A fake `ssh` that logs its arguments, one per line, then runs its last
 * argument here under `setsid`, so the remote shell leads its own group as
 * under `sshd`. Returns its path and its log.
 */
export function fakeSsh(dir: string): { readonly path: string; readonly log: () => string[] } {
  const path = join(dir, "fake-ssh");
  const log = join(dir, "ssh.log");
  writeFileSync(
    path,
    `#!/bin/sh\nprintf '%s\\n' "--call" "$@" >> '${log}'\nfor last; do :; done\nexec setsid sh -c "$last"\n`,
  );
  chmodSync(path, 0o755);
  return { path, log: () => readFileSync(log, "utf8").split("\n") };
}

/** A remote placement whose tree is `treeRoot` here, `envPath` first on its `PATH`. */
export function remoteOutcome(ssh: string, treeRoot: string, envPath: string): ExecBeginOutcome {
  return {
    placement: "remote",
    machineId: "cmd:box-1",
    pool: "lan-1",
    ssh: { destination: "build-box", args: ["-o", "ControlPath=/tmp/sq-test.sock"], ssh },
    treeRoot,
    envPath,
    nodeVersion: "v24.1.0",
    platform: "linux",
  };
}

/**
 * A stand-in daemon: holds, places with `begin` after one pending status,
 * ends with `end`; `atEnd` is the number of holds the store had when
 * `exec-end` came.
 */
export function standIn(
  begin: ExecBeginOutcome | null,
  holds: () => readonly unknown[],
  end: ExecEndOutcome = { kind: "swept", deleted: 2 },
) {
  const asked: string[] = [];
  let atEnd = -1;
  const base = { schemaVersion: 1, ok: true } as const;
  const ask = async (_root: AbsolutePath, request: DaemonRequest) => {
    asked.push(request.type);
    const answer = (() => {
      switch (request.type) {
        case "hold":
          return { type: "hold", requestId: "h", settled: true, holding: true, error: null };
        case "exec-begin":
          return { type: "exec-begin", requestId: "b", settled: false, outcome: null, error: null };
        case "exec-begin-status":
          return { type: "exec-begin", requestId: "b", settled: true, outcome: begin, error: null };
        case "exec-end":
          atEnd = holds().length;
          return { type: "exec-end", requestId: "e", settled: true, outcome: end, error: null };
        default:
          return { type: "resume" };
      }
    })();
    return { ...base, ...answer } as DaemonResponse;
  };
  return { ask, asked, atEnd: () => atEnd };
}
