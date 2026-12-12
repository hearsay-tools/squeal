import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { worktreeIdFor } from "../../../src/core/fs/git-layout.js";
import type { PsPlaces } from "../../../src/core/ps/model.js";
import { lockFileFor } from "../../../src/core/store/paths.js";
import type { FixtureProcess } from "../../ps/fixture.js";
import { daemonProcess, type FixtureRepo, NODE } from "../../ps/fixture-stores.js";
import {
  addTicks,
  config,
  consumer,
  endProcess,
  forkWorker,
  gitChild,
  Host,
  MINUTE,
  NOW,
  plain,
  put,
  registeredAt,
  tokenOf,
  waiter,
  writeCpuTimes,
} from "./common.js";
import type { Built, SnapshotCase } from "./host.js";

/** `p` without memory lines in its status. */
function withoutMemory(p: FixtureProcess): FixtureProcess {
  const { memoryKb: _, ...rest } = p;
  return rest;
}

/*
 * Row 032-23: the snapshot of a busy host (`snapshot.ts`,
 * `snapshot-shape.ts`, `snapshot-unknown.ts`) through `--json`,
 * `--repo --json` and `--full --json`. `alpha` has two worktrees, each with
 * a daemon (the linked one's pid is lower, so the order is by root first);
 * `beta` has a Codex daemon; daemon 840 has a relative root, so no common
 * dir; `delta`'s daemon runs a script outside any `dist` and has no
 * record, so no version; `gamma` has a lock file and a stale socket but no
 * daemon. In the window daemon 800 and its test process 900 add CPU, 900's
 * `git` 901 and 903 end (900 waited for them), a `git` 902 is born under
 * 900, eleven escaped processes end, and the host's CPU times move.
 */

/** A linked worktree `<base>/<name>` of `main`, with its admin folder and lock file. */
export function linkedWorktree(base: string, main: FixtureRepo, name: string): FixtureRepo {
  const root = join(base, name);
  const admin = join(main.commonDir, "worktrees", name);
  put(root, ".git", `gitdir: ${admin}\n`);
  put(admin, "gitdir", `${join(root, ".git")}\n`);
  put(admin, "commondir", "../..\n");
  const id = worktreeIdFor(root);
  const lockPath = lockFileFor(main.commonDir, id);
  writeFileSync(lockPath, "");
  return { root, commonDir: main.commonDir, id, lockPath, storePath: main.storePath };
}

/** A tracked remote machine (`remote-machines.json`), at `destination`, of worktree `worktreeId`. */
export function machine(
  provider: string,
  id: string,
  worktreeId: string,
  destination: string,
  status: string,
): object {
  return {
    provider,
    id,
    worktreeId,
    worktreeRoot: "/work/repo",
    repositoryKey: "/work/repo",
    destination,
    sshArgs: [],
    places: { cache: ".cache", node: "node" },
    capabilities: { hasGitRepository: true, sleepOnIdle: true, ephemeralHostKey: true },
    status,
    createdAt: NOW - 3_600_000,
    lastUsedAt: NOW - MINUTE,
  };
}

const ssh = (pid: number, ppid: number, target: string): FixtureProcess =>
  plain(pid, ppid, {
    pgid: ppid,
    comm: "ssh",
    ageS: 500,
    cmdline: ["/usr/bin/ssh", "-T", target, "node squeal.mjs runner-host /r --runner vitest"],
  });

function busyHost(base: string, places: PsPlaces): Built {
  const h = new Host(base, places);
  h.claudeInstalls("0.1.235");
  const [alpha, beta, gamma] = ["alpha", "beta", "gamma"].map((n) => h.repo(n)) as [
    FixtureRepo,
    FixtureRepo,
    FixtureRepo,
  ];
  const wt = linkedWorktree(base, alpha, "alpha-wt");
  const alphaScript = h.script("claude", "0.1.235");
  config(alpha.root, { runner: { timeoutMs: null } });

  const d800 = h.serve({
    pid: 800,
    repo: alpha,
    fill: (store) => {
      const start = registeredAt(600);
      const files = (n: number) =>
        Array.from({ length: n }, (_, i) => ({ project: "default", path: `test/${i}.test.ts` }));
      store.runs.start({
        id: "edit",
        worktreeId: alpha.id,
        revision: 1,
        testFiles: files(2),
        checkpointId: null,
        logDir: "/work/runs",
        startedAt: start + 5_000,
      });
      store.checkpoints.start({
        id: "cp-1",
        worktreeId: alpha.id,
        revision: 2,
        kind: "run-all",
        testFiles: files(3),
        startedAt: start + 7_000,
      });
      consumer(store, alpha, "s-alive", {
        harness: { pid: 1049, startTicks: (600_000 - 590_000) * 100 },
        version: "0.1.235",
      });
    },
  });
  h.serve({ pid: 795, repo: wt });
  h.serve({ pid: 810, repo: beta, script: h.script("codex", "0.1.234"), ageS: 300 });
  h.process(daemonProcess({ pid: 840, root: ".", script: alphaScript }));
  // A script outside any `dist`, and no record: no version is known.
  h.serve({ pid: 830, repo: h.repo("delta"), script: h.file("bin/squeal.mjs"), record: null });

  const d900 = forkWorker(900, 800, `${tokenOf(800)}:vitest`);
  h.process(
    d900,
    gitChild(901, 900),
    plain(950, 1049, {
      comm: "chrome",
      nice: 10,
      ageS: 40,
      lifeCpuPct: 15,
      cmdline: ["/usr/bin/google-chrome", "--no-first-run"],
      environ: { SQUEAL_DAEMON_CHILD: `${tokenOf(800)}:slow:vitest` },
    }),
    plain(951, 950, {
      comm: "chrome",
      ageS: 39,
      cmdline: ["/usr/bin/google-chrome", "--type=renderer"],
    }),
    // No memory lines in its status: its memory cannot be read.
    withoutMemory(forkWorker(910, 810, `${tokenOf(810)}:vitest`, { ageS: 30 })),
    gitChild(903, 900),
    // Eleven escaped processes that end in the window, under no process `ps` measures.
    ...Array.from({ length: 11 }, (_, i) =>
      plain(1500 + i, 1049, {
        comm: "node",
        ageS: 20,
        environ: { SQUEAL_DAEMON_CHILD: `${tokenOf(800)}:vitest` },
      }),
    ),
    plain(960, 800, {
      pgid: 800,
      comm: "MainThread",
      ageS: 500,
      cmdline: [NODE, alphaScript, "runner-host", alpha.root, "--runner", "pytest"],
    }),
    // A worker of the local runner host, which ends in the window: the host holds its bound.
    plain(962, 960, { pgid: 800, comm: "python3", ageS: 100, lifeCpuPct: 20 }),
    ssh(961, 800, "box"),
    ssh(966, 795, "box2"),
    ssh(967, 810, "nowhere"),
    plain(970, 1049, {
      comm: "node",
      ageS: 500,
      cmdline: [NODE, alphaScript, "store-process", alpha.commonDir, "--store", "code"],
    }),
    waiter(720, 999),
  );

  put(
    base,
    "state/squeal/remote-machines.json",
    JSON.stringify({
      v: 1,
      machines: [
        {
          ...machine("slot", "slot:local:0", alpha.id, "box", "awake"),
          pool: "local",
          slotIndex: 0,
        },
        machine("agent37", "agent37:vm:zzz", "other-worktree", "box", "sleeping"),
        machine("agent37", "agent37:vm:abc", alpha.id, "box", "awake"),
        machine("agent37", "agent37:vm:b2", "other-worktree", "box2", "sleeping"),
      ],
    }),
  );

  const pool0 = h.file(`${h.user}/pool.0.lock`);
  h.lock(800, pool0);
  h.file(`${h.user}/pool.9.lock`);
  h.file(`${h.user}/squeal-sessions/s1`);
  h.file("run/squeal-sessions/s2");
  h.file(`${h.rel(alpha.commonDir)}/squeal/locks/waiter-x.sqlite`);
  h.file(`${h.rel(alpha.commonDir)}/squeal/locks/0123456789abcdef.sqlite`);
  const alphaSock = `run/squeal-${alpha.id}.sock`;
  h.file(alphaSock, "", NOW - 500_000);
  h.file(`run/squeal-${gamma.id}.sock`, "", NOW - 86_400_000);
  h.file(`${h.user}/squeal-0123456789abcdef.sock`, "", NOW - 3_600_000.5);
  // A status with memory lines but no `VmSwap`.
  writeFileSync(
    join(base, "proc/960/status"),
    "Name:\tMainThread\nPid:\t960\nPPid:\t800\nRssAnon:\t    3000 kB\nRssShmem:\t       0 kB\n",
  );
  writeCpuTimes(base, 11_600_000, 3_400_000);
  const ss = [
    "Netid State  Recv-Q Send-Q Local Address:Port Peer Address:PortProcess",
    `u_str LISTEN 0      511    ${join(base, alphaSock)} 1057291937 * 0 <-> ino:{ino:${alphaSock}} dev:0/44 peers:`,
    "",
  ].join("\n");
  return {
    cwd: beta.root,
    roots: ["alpha", "alpha-wt", "beta", "gamma", "delta"],
    locks: h.locks,
    ss,
    mtimes: h.mtimes,
    during: () => {
      addTicks(base, d800, 50);
      addTicks(base, d900, 150, 300);
      endProcess(base, 901);
      endProcess(base, 903);
      endProcess(base, 962);
      for (let i = 0; i < 11; i++) endProcess(base, 1500 + i);
      h.process({ ...gitChild(902, 900), ageS: 1 });
      writeCpuTimes(base, 11_601_200, 3_400_400);
      return undefined;
    },
  };
}

export const SNAPSHOT_CASES: readonly SnapshotCase[] = [
  { name: "busy-json", argv: ["--json"], build: busyHost },
  {
    name: "busy-repo-json",
    argv: ["--repo", "--json"],
    build: (base, places) => ({ ...busyHost(base, places), cwd: join(base, "alpha-wt") }),
  },
  {
    name: "busy-full-json",
    argv: ["--full", "--json"],
    build: (base, places) => ({ ...busyHost(base, places), cwd: base }),
  },
  {
    name: "busy-other-user",
    argv: ["--json"],
    uid: "other",
    build: busyHost,
  },
];
