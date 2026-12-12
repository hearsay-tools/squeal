import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { departedMetaKey } from "../../../src/core/delivery/expiry.js";
import { worktreeIdFor } from "../../../src/core/fs/git-layout.js";
import { lockFileFor } from "../../../src/core/store/paths.js";
import { worktreeMetaKey } from "../../../src/core/types/store.js";
import { writeProcess } from "../../ps/fixture.js";
import {
  cacheScript,
  daemonProcess,
  daemonRecord,
  type FixtureRepo,
  HOME,
  lockLine,
  makeRepo,
  NODE,
  STARTED_AT,
  writeStore,
} from "../../ps/fixture-stores.js";
import type { HostCase } from "./host.js";
import { put } from "./host.js";

import { busy } from "./host-busy.js";
import { ALPHA_TOKEN, BETA_TOKEN, file, key, NOW, run, writeBase } from "./host-common.js";

/** Waiters, a starting daemon over a predecessor's row, and daemons found by their root or not at all. */
const fallbacks: HostCase = {
  name: "waiting-starting-and-fallbacks",
  build: (base) => {
    writeBase(base);
    const alpha = makeRepo(base, "alpha");
    const gamma = makeRepo(base, "gamma");
    const delta = makeRepo(base, "delta");
    const eps = makeRepo(base, "eps");
    mkdirSync(join(base, "gamma", "deep"), { recursive: true });
    const processes = [
      daemonProcess({ pid: 800, root: alpha.root, lockPath: alpha.lockPath }),
      daemonProcess({ pid: 810, root: alpha.root, lockPath: alpha.lockPath, awaitLock: true }),
      daemonProcess({ pid: 820, root: gamma.root, lockPath: gamma.lockPath, ageS: 60 }),
      daemonProcess({ pid: 830, root: delta.root }),
      daemonProcess({ pid: 840, root: "." }),
      daemonProcess({ pid: 850, root: join(base, "nonexistent") }),
      {
        ...daemonProcess({ pid: 860, root: alpha.root }),
        cmdline: [
          NODE,
          `${HOME}/hsq.mjs`,
          "job",
          "__supervise",
          "--",
          "node",
          "squeal.mjs",
          "daemon",
          alpha.root,
        ],
      },
      {
        ...daemonProcess({ pid: 861, root: eps.root, lockPath: eps.lockPath }),
        cmdline: [
          NODE,
          "--require",
          "/x.js",
          "/opt/squeal/dist/cli/index.js",
          "daemon",
          eps.root,
          "--await-lock",
          "abc",
        ],
      },
      {
        ...daemonProcess({ pid: 870, root: "rel" }),
        cmdline: [
          NODE,
          `${HOME}/.gemini/antigravity-cli/plugin_data/squeal/versions/0.1.600/dist/cli/squeal.mjs`,
          "daemon",
          "rel",
        ],
      },
      {
        ...daemonProcess({ pid: 871, root: "rel" }),
        cmdline: [
          NODE,
          "/usr/lib/node_modules/squeal-pi/dist/cli/squeal.mjs",
          "daemon",
          "rel",
          "--await-lock",
          "5000",
        ],
      },
      { ...daemonProcess({ pid: 872, root: alpha.root }), comm: "bash" },
      {
        ...daemonProcess({ pid: 873, root: alpha.root }),
        cmdline: [
          NODE,
          "--inspect",
          "app.js",
          cacheScript("claude", "0.1.1"),
          "daemon",
          alpha.root,
        ],
      },
    ];
    for (const p of processes) writeProcess(base, p);
    writeStore(alpha, daemonRecord(alpha, { token: ALPHA_TOKEN }), (store) => {
      store.meta.set(
        worktreeMetaKey("slowTier", alpha.id),
        JSON.stringify({ kind: "waiting", for: "slot" }),
      );
      store.meta.set(
        worktreeMetaKey("checkpointLanes", alpha.id),
        JSON.stringify(["fast", "slow"]),
      );
      store.checkpoints.start({
        id: "0",
        worktreeId: alpha.id,
        revision: 2,
        kind: "run-all",
        testFiles: [file("a")],
        startedAt: STARTED_AT + 1_000,
      });
    });
    // A predecessor registered 600 s ago; 820 started 60 s ago and has not registered.
    writeStore(gamma, daemonRecord(gamma, { token: BETA_TOKEN }), (store) =>
      run(store, gamma, "theirs", STARTED_AT + 1_000, ["a"]),
    );
    writeStore(delta, null);
    writeStore(eps, null);
    put(base, "gamma/squeal.config.json", JSON.stringify({ daemon: { idleExitMinutes: 5 } }));
    return {
      now: NOW,
      roots: ["alpha", "gamma", "delta", "eps"],
      locks: [
        lockLine(1, 800, key(base, alpha.lockPath)),
        lockLine(1, 810, key(base, alpha.lockPath), true),
        lockLine(2, 820, key(base, gamma.lockPath)),
        lockLine(3, 861, key(base, eps.lockPath)),
      ],
      locksAgain: [
        lockLine(1, 800, key(base, alpha.lockPath)),
        lockLine(2, 830, key(base, lockFileFor(delta.commonDir, delta.id))),
      ],
    };
  },
};

/** Two worktrees of one clone: one store, one read for both daemons. */
const linked: HostCase = {
  name: "two-worktrees-one-store",
  build: (base) => {
    writeBase(base);
    const alpha = makeRepo(base, "alpha");
    const root = join(base, "alpha-wt");
    mkdirSync(root);
    const id = worktreeIdFor(root);
    const lockPath = lockFileFor(alpha.commonDir, id);
    writeFileSync(lockPath, "");
    const wt: FixtureRepo = {
      root,
      commonDir: alpha.commonDir,
      id,
      lockPath,
      storePath: alpha.storePath,
    };
    writeProcess(base, daemonProcess({ pid: 800, root: alpha.root, lockPath: alpha.lockPath }));
    writeProcess(base, daemonProcess({ pid: 801, root, lockPath }));
    writeStore(alpha, daemonRecord(alpha, { token: ALPHA_TOKEN }), (store) => {
      run(store, alpha, "a-run", STARTED_AT + 1_000, ["a"]);
      store.worktrees.upsert({
        id: wt.id,
        root: wt.root,
        commonDir: wt.commonDir,
        isMain: false,
        registeredAt: STARTED_AT - 1_000,
        daemon: daemonRecord(wt, { token: BETA_TOKEN, heartbeatAt: STARTED_AT + 100_000 }),
      });
      run(store, wt, "wt-run", STARTED_AT + 2_000, ["b", "c"]);
    });
    return {
      now: NOW,
      roots: ["alpha", "alpha-wt"],
      locks: [lockLine(1, 800, key(base, alpha.lockPath)), lockLine(2, 801, key(base, lockPath))],
    };
  },
};

export function oneDaemon(base: string) {
  writeBase(base);
  const alpha = makeRepo(base, "alpha");
  writeProcess(base, daemonProcess({ pid: 800, root: alpha.root, lockPath: alpha.lockPath }));
  writeProcess(base, {
    pid: 970,
    ppid: 1049,
    pgid: 970,
    comm: "node",
    nice: 0,
    ageS: 50,
    lifeCpuPct: 1,
    cmdline: [NODE, "/opt/squeal.mjs", "store-process", alpha.commonDir],
  });
  writeStore(alpha, daemonRecord(alpha, { token: ALPHA_TOKEN, heartbeatAt: NOW - 5_000 }));
  return alpha;
}

const firstLost: HostCase = {
  name: "first-locks-reading-lost",
  build: (base) => {
    const alpha = oneDaemon(base);
    // Its socket's holder, named from the daemon alone, stands when the second reading comes.
    const sock = put(base, `run/squeal-${alpha.id}.sock`).slice(base.length + 1);
    return {
      now: NOW,
      roots: ["alpha"],
      mtimes: { [sock]: NOW - 30_000 },
      locks: null,
      locksAgain: [lockLine(1, 800, key(base, alpha.lockPath))],
    };
  },
};

const secondLost: HostCase = {
  name: "second-locks-reading-lost",
  build: (base) => {
    oneDaemon(base);
    return { now: NOW, roots: ["alpha"], locks: [], locksAgain: null };
  },
};

const blind: HostCase = {
  name: "without-locks",
  build: (base) => {
    oneDaemon(base);
    return { now: NOW, roots: ["alpha"], locks: [], withoutLocks: true };
  },
};

/** Stores that cannot be read, or hold values of a format this release does not know. */
const unreadable: HostCase = {
  name: "unreadable-stores",
  build: (base) => {
    writeBase(base);
    const names = ["s0", "s1", "s2", "s3", "s4", "s5", "s6"];
    const repos = names.map((n) => makeRepo(base, n));
    for (const [i, r] of repos.entries())
      writeProcess(base, daemonProcess({ pid: 800 + i, root: r.root, lockPath: r.lockPath }));
    const [s0, s1, s2, s3, s4, s5] = repos as [
      FixtureRepo,
      FixtureRepo,
      FixtureRepo,
      FixtureRepo,
      FixtureRepo,
      FixtureRepo,
    ];
    writeFileSync(s0.storePath, "");
    writeFileSync(s1.storePath, "not a database ".repeat(40));
    writeFileSync(s2.storePath, "");
    writeFileSync(`${s2.storePath}-wal`, "frames");
    writeStore(s3, daemonRecord(s3), (store) => run(store, s3, "r", STARTED_AT + 1_000, ["a"]));
    const db3 = new DatabaseSync(s3.storePath);
    db3.exec(`UPDATE runs SET test_files = '{"a":1}'`);
    db3.close();
    writeStore(s4, daemonRecord(s4, { token: ALPHA_TOKEN }), (store) => {
      const consumer = { worktreeId: s4.id, sessionId: "s", agentId: "main" };
      store.consumers.register(consumer, STARTED_AT);
      store.meta.set(worktreeMetaKey("daemonToken", s4.id), "not json");
      store.meta.set(worktreeMetaKey("slowTier", s4.id), "42");
      store.meta.set(worktreeMetaKey("checkpointLanes", s4.id), '"x"');
      store.meta.set(
        worktreeMetaKey("harnessProcess", s4.id),
        JSON.stringify({ "s\nmain": { pid: "1" } }),
      );
      store.meta.set(worktreeMetaKey("consumerVersion", s4.id), JSON.stringify({ "s\nmain": 7 }));
      store.meta.set(departedMetaKey(s4.id), "1e999");
      store.meta.set(worktreeMetaKey("daemonUsed", s4.id), JSON.stringify({ v: 2 }));
      store.checkpoints.start({
        id: "cp",
        worktreeId: s4.id,
        revision: 1,
        kind: "run-all",
        testFiles: [file("a")],
        startedAt: STARTED_AT + 1_000,
      });
    });
    writeStore(s5, daemonRecord(s5));
    const db5 = new DatabaseSync(s5.storePath);
    db5.exec(`UPDATE worktrees SET daemon_heartbeat_at = NULL`);
    db5.close();
    // s6 has its lock file and no store.
    return {
      now: NOW,
      roots: names,
      locks: repos.map((r, i) => lockLine(i + 1, 800 + i, key(base, r.lockPath))),
    };
  },
};

export const HOST_CASES: readonly HostCase[] = [
  busy,
  fallbacks,
  linked,
  firstLost,
  secondLost,
  blind,
  unreadable,
];
