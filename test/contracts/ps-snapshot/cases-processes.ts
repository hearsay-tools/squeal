import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import type { PsPlaces } from "../../../src/core/ps/model.js";
import { commandHoldMetaKey } from "../../../src/core/scheduler/hold-rows.js";
import { type FixtureProcess, startTicksOf } from "../../ps/fixture.js";
import { type FixtureRepo, writeStore } from "../../ps/fixture-stores.js";
import { smallHost } from "./cases-window.js";
import { config, endProcess, forkWorker, Host, NOW, plain, tokenOf, waiter } from "./common.js";
import { type Built, envUnder, type SnapshotCase } from "./host.js";

/*
 * Row 032-23: the process and file flags (`flags-processes.ts`,
 * `flags-files.ts`) and the held commands (`held-commands.ts`, spec 030
 * D6.1) through the command. `processes-and-files` runs `--full --json`, so
 * the descendants and the unflagged files are listed: an overdue carrier and
 * an overdue marked descendant, orphan test processes (one claimed, one too
 * young, one that ends in the window), orphan waiters, a foreign permit,
 * stale and listened-at sockets and stale pool marks in both pool folders.
 * `held-commands` has a local and a remote hold of `alpha`, a hold of
 * `beta`'s store with no daemon, and an exec mark with its permit.
 */

const UNKNOWN_TOKEN = "ffffffff-0000-4000-8000-000000000000";

function processesAndFiles(base: string, places: PsPlaces): Built {
  const h = new Host(base, places);
  h.claudeInstalls("0.1.235");
  const alpha = h.repo("alpha");
  const beta = h.repo("beta");
  config(alpha.root, { runner: { timeoutMs: 60_000 } });
  h.serve({ pid: 4000, repo: alpha });
  const mark = `${tokenOf(4000)}:vitest`;
  const marked = (pid: number, ppid: number, ageS: number, over: Partial<FixtureProcess> = {}) =>
    plain(pid, ppid, { comm: "node", ageS, environ: { SQUEAL_DAEMON_CHILD: mark }, ...over });
  h.process(
    forkWorker(4010, 4000, mark, { ageS: 300 }),
    marked(4011, 4010, 300),
    plain(4012, 4010, { ageS: 300 }),
    marked(4020, 1049, 300, {
      comm: "chrome",
      environ: { SQUEAL_DAEMON_CHILD: `${tokenOf(4000)}:slow:vitest` },
    }),
    marked(4030, 1049, 30),
    marked(4040, 1049, 120, { environ: { SQUEAL_DAEMON_CHILD: `${UNKNOWN_TOKEN}:vitest` } }),
    marked(4041, 1049, 30, { environ: { SQUEAL_DAEMON_CHILD: `${UNKNOWN_TOKEN}:vitest` } }),
    marked(4042, 1049, 120, { environ: { SQUEAL_DAEMON_CHILD: `${UNKNOWN_TOKEN}:vitest` } }),
    marked(4043, 1049, 120, { environ: { SQUEAL_DAEMON_CHILD: `${UNKNOWN_TOKEN}:vitest` } }),
    waiter(720, 999),
    waiter(721, 1049),
    plain(723, 1049),
    waiter(722, 723),
    plain(4050, 1049, { comm: "sleep", cmdline: ["sleep", "1000"] }),
  );
  const pool = (name: string) => h.file(`${h.user}/${name}`);
  h.lock(4000, pool("pool.0.lock"));
  h.lock(4050, pool("pool.1.lock"));
  // A permit holder no process table holds.
  h.lock(6000, pool("pool.2.lock"));
  pool("pool.9.lock");
  const stale = NOW - 60_000;
  h.file(`${h.user}/pool.mark.0011223344556677`, "{}", stale);
  h.file(`${h.user}/pool.mark.fresh`, "{}", NOW - 1_000);
  h.file(`${h.user}/pool.mark.a.tmp`, "{}", stale);
  h.file(`${h.user}/pool.mark.exec.e1`, "{}", stale);
  mkdirSync(join(base, h.user, "pool.mark.dir"));
  h.file("run/squeal/pool.mark.run1", "{}\n", NOW - 31_000);
  h.file(`${h.user}/squeal-sessions/s1`);
  h.file(`${h.user}/squeal-sessions/s2`);
  h.file("run/squeal-sessions/s3");
  h.file(`${h.rel(alpha.commonDir)}/squeal/locks/waiter-a.sqlite`);
  h.file(`${h.rel(beta.commonDir)}/squeal/locks/waiter-b.sqlite`);
  h.file(`${h.rel(alpha.commonDir)}/squeal/locks/notes.txt`);
  const listened = `run/squeal-${beta.id}.sock`;
  h.file(listened, "", NOW - 7_200_000);
  h.file(`run/squeal-${alpha.id}.sock`, "", NOW - 600_000);
  h.file("run/squeal-0123456789abcdef.sock", "", NOW - 86_400_000);
  h.file("run/squeal-XYZ.sock", "", NOW - 86_400_000);
  const ss = [
    "Netid State  Recv-Q Send-Q Local Address:Port Peer Address:PortProcess",
    `u_str LISTEN 0      511    ${join(base, listened)} 1057291937 * 0 <-> ino:{ino:${listened}} dev:0/44 peers:`,
    "",
  ].join("\n");
  return {
    cwd: alpha.root,
    roots: ["alpha", "beta"],
    locks: h.locks,
    ss,
    mtimes: h.mtimes,
    during: () => {
      endProcess(base, 4042);
      // Pid 4043 ended and was taken again: a new start, the same mark.
      h.process(
        marked(4043, 1049, 1, { environ: { SQUEAL_DAEMON_CHILD: `${UNKNOWN_TOKEN}:vitest` } }),
      );
      return undefined;
    },
  };
}

const harness = (p: FixtureProcess) => ({
  pid: p.pid,
  startTime: startTicksOf(p),
  pidNamespace: "pid:[4026531836]",
});

const entry = (token: string, more: Record<string, unknown>) => ({
  token,
  since: NOW - 10_000,
  until: NOW + 60_000,
  command: `make ${token}`,
  wrapper: null,
  child: null,
  ...more,
});

function held(base: string, places: PsPlaces): Built {
  const h = new Host(base, places);
  h.claudeInstalls("0.1.235");
  const [alpha, beta] = ["alpha", "beta"].map((n) => h.repo(n)) as [FixtureRepo, FixtureRepo];
  const proc = (pid: number, ppid: number, comm = "node"): FixtureProcess =>
    plain(pid, ppid, {
      comm,
      ageS: 30,
      cmdline: ["node", "/work/squeal.mjs", "exec", "--", "make"],
    });
  const [w1, c1, below1, w2, s2, c5, e1] = [
    proc(1300, 1049),
    proc(1301, 1300),
    proc(1302, 1301, "make"),
    proc(1310, 1049),
    proc(1311, 1310, "ssh"),
    proc(1330, 1049),
    proc(1400, 1049),
  ];
  h.process(w1, c1, below1, w2, s2, c5, e1);
  h.serve({
    pid: 800,
    repo: alpha,
    fill: (store) =>
      store.meta.set(
        commandHoldMetaKey(alpha.id),
        JSON.stringify({
          v: 1,
          entries: [
            entry("local", { wrapper: harness(w1), child: harness(c1), placement: "local" }),
            entry("remote", {
              wrapper: harness(w2),
              child: harness(s2),
              placement: "remote",
              remoteMachineId: "agent37:vm:abc",
            }),
            entry("expired", { wrapper: harness(w1), until: NOW }),
          ],
        }),
      ),
  });
  writeStore(beta, null, (store) =>
    store.meta.set(
      commandHoldMetaKey(beta.id),
      JSON.stringify({ v: 1, entries: [entry("beta", { wrapper: harness(c5) })] }),
    ),
  );
  const exec = (pid: number, more: Record<string, unknown> = {}) =>
    JSON.stringify({
      id: `exec-${pid}`,
      want: 1,
      grant: 1,
      since: NOW - 5_000,
      kind: "exec",
      pid,
      permitIndex: 3,
      worktreeId: alpha.id,
      command: `run ${pid}`,
      ...more,
    });
  h.file(`${h.user}/pool.mark.x1`, exec(1300), NOW - 1_000);
  h.file(
    `${h.user}/pool.mark.x2`,
    exec(1400, { worktreeId: beta.id, permitIndex: 4 }),
    NOW - 2_000,
  );
  h.lock(1301, h.file(`${h.user}/pool.3.lock`));
  h.lock(1400, h.file(`${h.user}/pool.4.lock`));
  return { cwd: alpha.root, roots: ["alpha", "beta"], locks: h.locks, mtimes: h.mtimes };
}

/**
 * The small host with `runner.timeoutMs` 1 s and a marked descendant of 900,
 * five minutes old: overdue. In the window `alpha`'s store gains a `-wal`
 * with bytes and no `-shm`, so the second reading has no work of daemon 800
 * and the flag reads the first's.
 */
function overdueStoreLost(base: string, places: PsPlaces): Built {
  const built = smallHost(base, places);
  const { h, alpha } = built;
  config(alpha.root, { runner: { timeoutMs: 1_000 } });
  const mark = `${tokenOf(800)}:vitest`;
  h.process(plain(902, 900, { comm: "node", ageS: 300, environ: { SQUEAL_DAEMON_CHILD: mark } }));
  return {
    ...built,
    during: () => {
      built.during?.();
      rmSync(`${alpha.storePath}-shm`, { force: true });
      writeFileSync(`${alpha.storePath}-wal`, "not a write-ahead log\n");
      return undefined;
    },
  };
}

export const PROCESS_CASES: readonly SnapshotCase[] = [
  { name: "processes-and-files-full", argv: ["--full", "--json"], build: processesAndFiles },
  {
    name: "processes-and-files-repo",
    argv: ["--repo", "--json"],
    build: (base, places) => ({ ...processesAndFiles(base, places), cwd: join(base, "beta") }),
  },
  {
    name: "processes-and-files-no-runtime-dir",
    argv: ["--full", "--json"],
    build: (base, places) => {
      const { XDG_RUNTIME_DIR: _, ...env } = envUnder(base);
      return { ...processesAndFiles(base, places), env };
    },
  },
  { name: "overdue-store-lost-in-window", argv: ["--json"], build: overdueStoreLost },
  { name: "held-commands", argv: ["--json"], build: held },
  {
    name: "held-commands-repo",
    argv: ["--repo", "--json"],
    build: (base, places) => ({ ...held(base, places), cwd: join(base, "beta") }),
  },
];
