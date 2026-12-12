import { join } from "node:path";
import { recordDaemonUsed } from "../../../src/core/daemon/last-use.js";
import { recordVersion } from "../../../src/core/delivery/consumer-version.js";
import { departedMetaKey } from "../../../src/core/delivery/expiry.js";
import { recordHarness } from "../../../src/core/delivery/harness-process.js";
import { publishSlowActivity } from "../../../src/core/slow/state.js";
import { startTicksOf, writeProcess } from "../../ps/fixture.js";
import {
  cacheScript,
  daemonProcess,
  daemonRecord,
  HOME,
  lockLine,
  makeRepo,
  NODE,
  PID_NAMESPACE,
  STARTED_AT,
  writeStore,
} from "../../ps/fixture-stores.js";
import type { HostCase } from "./host.js";
import { put } from "./host.js";

import {
  ALPHA_TOKEN,
  BASE_PROCESSES,
  BETA_TOKEN,
  file,
  key,
  NOW,
  rel,
  run,
  writeBase,
} from "./host-common.js";

/** A busy host: two daemons, their test processes and runner hosts, a store process, the pool and the sockets. */
export const busy: HostCase = {
  name: "daemons-tests-and-pool",
  build: (base, places) => {
    writeBase(base);
    const alpha = makeRepo(base, "alpha");
    const beta = makeRepo(base, "beta");
    const user = join(places.tempDir, `squeal-${places.uid}`);
    const alphaScript = cacheScript("claude", "0.1.235");
    const processes = [
      daemonProcess({ pid: 800, root: alpha.root, lockPath: alpha.lockPath }),
      {
        ...daemonProcess({ pid: 801, root: beta.root, lockPath: beta.lockPath, ageS: 300 }),
        cmdline: [NODE, cacheScript("codex", "0.1.234"), "daemon", beta.root],
      },
      {
        pid: 900,
        ppid: 801,
        pgid: 801,
        comm: "MainThread",
        nice: 10,
        ageS: 7,
        lifeCpuPct: 40,
        cmdline: [NODE, `${HOME}/projects/beta/node_modules/vitest/dist/workers/forks.js`],
        environ: { SQUEAL_DAEMON_CHILD: `${BETA_TOKEN}:vitest` },
        memoryKb: { anon: 150_000, shmem: 0, swap: 0 },
      },
      {
        pid: 901,
        ppid: 900,
        pgid: 801,
        comm: "git",
        nice: 10,
        ageS: 1,
        lifeCpuPct: 30,
        cmdline: ["git", "status"],
        environ: { SQUEAL_DAEMON_CHILD: `${BETA_TOKEN}:vitest` },
      },
      {
        pid: 950,
        ppid: 1049,
        pgid: 950,
        comm: "chrome",
        nice: 10,
        ageS: 40,
        lifeCpuPct: 15,
        cmdline: ["/usr/bin/google-chrome", "--no-first-run"],
        environ: { SQUEAL_DAEMON_CHILD: `${ALPHA_TOKEN}:slow:vitest#run-slow` },
      },
      {
        pid: 951,
        ppid: 950,
        pgid: 950,
        comm: "chrome",
        nice: 10,
        ageS: 39,
        lifeCpuPct: 1,
        cmdline: ["/usr/bin/google-chrome", "--type=renderer"],
      },
      {
        pid: 960,
        ppid: 800,
        pgid: 800,
        comm: "MainThread",
        nice: 0,
        ageS: 500,
        lifeCpuPct: 1,
        cmdline: [NODE, alphaScript, "runner-host", alpha.root, "--runner", "pytest"],
      },
      {
        pid: 961,
        ppid: 800,
        pgid: 800,
        comm: "ssh",
        nice: 0,
        ageS: 500,
        lifeCpuPct: 1,
        cmdline: ["/usr/bin/ssh", "-T", "box", "node squeal.mjs runner-host /r --runner vitest"],
      },
      {
        pid: 970,
        ppid: 1049,
        pgid: 970,
        comm: "node",
        nice: 0,
        ageS: 500,
        lifeCpuPct: 1,
        cmdline: [NODE, alphaScript, "store-process", alpha.commonDir, "--store", "code"],
      },
      {
        pid: 971,
        ppid: 1049,
        pgid: 971,
        comm: "node",
        nice: 0,
        ageS: 500,
        lifeCpuPct: 1,
        cmdline: [NODE, "squeal", "store-process"],
      },
      {
        pid: 980,
        ppid: 1049,
        pgid: 980,
        comm: "node",
        nice: 0,
        ageS: 50,
        lifeCpuPct: 1,
        cmdline: [NODE, "x.js"],
        environ: { SQUEAL_DAEMON_CHILD: "ffffffff-0000-0000-0000-000000000000:vitest" },
      },
      {
        pid: 990,
        ppid: 800,
        pgid: 800,
        comm: "MainThread",
        nice: 0,
        ageS: 5,
        lifeCpuPct: 50,
        cmdline: [NODE, "--test", "--test-reporter=tap", "test/a.test.mjs", "test/b.test.mjs"],
        environ: { SQUEAL_DAEMON_CHILD: `${ALPHA_TOKEN}:` },
      },
      {
        pid: 991,
        ppid: 800,
        pgid: 800,
        comm: "python3",
        nice: 0,
        ageS: 5,
        lifeCpuPct: 50,
        cmdline: ["/usr/bin/python3", "-m", "pytest", "-q", "--basetemp=/tmp/b", "tests/t.py"],
        environ: { SQUEAL_DAEMON_CHILD: `${ALPHA_TOKEN}:slow:pytest` },
      },
    ];
    for (const p of processes) writeProcess(base, p);
    writeStore(alpha, daemonRecord(alpha, { token: ALPHA_TOKEN }), (store) => {
      run(store, alpha, "edit", STARTED_AT + 5_000, ["test/a.test.ts", "test/b.test.ts"]);
      run(store, alpha, "slow-run", STARTED_AT + 6_000, ["test/c.test.ts"]);
      run(store, alpha, "old", STARTED_AT - 60_000, ["test/a.test.ts"]);
      store.checkpoints.start({
        id: "cp-slow",
        worktreeId: alpha.id,
        revision: 2,
        kind: "run-all",
        testFiles: [file("test/d.test.ts")],
        startedAt: STARTED_AT + 7_000,
        lane: "slow",
      });
      run(store, alpha, "tier", STARTED_AT + 8_000, ["test/d.test.ts"], "cp-slow");
      publishSlowActivity(store, alpha.id, {
        kind: "running",
        path: "test/c.test.ts",
        since: STARTED_AT + 6_000,
        lastDurationMs: null,
      });
      const consumer = (sessionId: string) => ({
        worktreeId: alpha.id,
        sessionId,
        agentId: "main",
      });
      for (const s of ["s-alive", "s-gone", "s-none"])
        store.consumers.register(consumer(s), STARTED_AT + 10_000);
      const systemd = BASE_PROCESSES.find((p) => p.pid === 1049);
      if (systemd === undefined) throw new Error("no systemd");
      const ticks = startTicksOf(systemd);
      recordHarness(store, consumer("s-alive"), {
        pid: 1049,
        startTime: ticks,
        pidNamespace: PID_NAMESPACE,
      });
      recordHarness(store, consumer("s-gone"), {
        pid: 4999,
        startTime: ticks,
        pidNamespace: PID_NAMESPACE,
      });
      recordVersion(store, consumer("s-alive"), "0.1.235");
      recordDaemonUsed(store, alpha.id, {
        usedAt: STARTED_AT + 9_000,
        activeAt: STARTED_AT + 9_500,
      });
      store.meta.set(departedMetaKey(alpha.id), String(STARTED_AT + 20_000));
    });
    put(base, "alpha/squeal.config.json", JSON.stringify({ runner: { timeoutMs: null } }));
    put(
      base,
      rel(base, places.userConfig),
      JSON.stringify({ capacity: { hostSlots: 3, backgroundShare: 0.5 } }),
    );
    const pool0 = put(base, rel(base, join(user, "pool.0.lock")));
    const pool1 = put(base, rel(base, join(user, "pool.1.lock")));
    const repoSlow = put(base, rel(base, join(user, "repo.0123456789abcdef", "slow.lock")));
    put(base, rel(base, join(user, "repo.0123456789abcdef", "pool.0.lock")));
    put(base, rel(base, join(user, "repo.notakey", "slow.lock")));
    put(base, rel(base, join(user, "group.lint.0.lock")));
    put(base, rel(base, join(user, "pool.x.lock")));
    const runSlow = put(base, "run/squeal/slow.1.lock");
    const alphaSock = put(base, `run/squeal-${alpha.id}.sock`);
    put(base, rel(base, join(user, `squeal-${beta.id}.sock`)));
    put(base, "run/squeal-0123456789abcdef.sock");
    put(base, "run/squeal-XYZ.sock");
    const ss = [
      "Netid State  Recv-Q Send-Q Local Address:Port Peer Address:PortProcess",
      `u_str LISTEN 0      511    ${alphaSock} 1057291937 * 0 <-> ino:{ino:${rel(base, alphaSock)}} dev:0/44 peers:`,
      "",
    ].join("\n");
    return {
      now: NOW,
      roots: ["alpha", "beta"],
      ss,
      mtimes: {
        [rel(base, alphaSock)]: STARTED_AT + 1_000,
        [rel(base, join(user, `squeal-${beta.id}.sock`))]: STARTED_AT + 2_000.5,
        "run/squeal-0123456789abcdef.sock": STARTED_AT - 86_400_000,
      },
      locks: [
        lockLine(1, 800, key(base, alpha.lockPath)),
        lockLine(2, 801, key(base, beta.lockPath)),
        lockLine(3, 800, key(base, pool0)),
        lockLine(4, 1200, key(base, pool1)),
        lockLine(5, 801, key(base, repoSlow)),
        lockLine(6, 800, key(base, runSlow), true),
        `7: POSIX  ADVISORY  READ 801 ${key(base, runSlow)} 0 EOF`,
      ],
      locksAgain: [
        lockLine(1, 800, key(base, alpha.lockPath)),
        lockLine(2, 801, key(base, beta.lockPath)),
        lockLine(3, 800, key(base, runSlow)),
      ],
    };
  },
};
