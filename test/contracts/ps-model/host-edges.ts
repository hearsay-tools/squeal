import { mkdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { worktreeMetaKey } from "../../../src/core/types/store.js";
import { writeProcess } from "../../ps/fixture.js";
import {
  daemonProcess,
  daemonRecord,
  HOME,
  lockLine,
  makeRepo,
  STARTED_AT,
  writeStore,
} from "../../ps/fixture-stores.js";
import { type HostCase, put } from "./host.js";
import { busy } from "./host-busy.js";
import { oneDaemon } from "./host-cases.js";
import { ALPHA_TOKEN, BETA_TOKEN, file, key, NOW, rel, run, writeBase } from "./host-common.js";

/*
 * Row 032-20: host cases for the branches the others leave: a daemon's lock
 * seen only in the window's second reading (its socket's holder is named
 * then), a socket link whose target is gone, marks of a token no daemon
 * has with a parent cycle among them, a store with no tables, and permit files on a
 * source without locks.
 */

const child = (pid: number, ppid: number) => ({
  pid,
  ppid,
  pgid: pid,
  comm: "node",
  nice: 0,
  ageS: 40,
  lifeCpuPct: 1,
  cmdline: ["node", `w${pid}`],
});
const marked = (pid: number, ppid: number, mark: string) => ({
  ...child(pid, ppid),
  environ: { SQUEAL_DAEMON_CHILD: mark },
});
/** A process whose command line cannot be read. */
const noCmdline = (base: string, pid: number) => rmSync(join(base, "proc", String(pid), "cmdline"));

const secondReading: HostCase = {
  name: "second-reading-and-edges",
  build: (base, places) => {
    const alpha = oneDaemon(base);
    const sock = put(base, `run/squeal-${alpha.id}.sock`);
    symlinkSync(
      join(base, "run", "gone"),
      join(places.tempDir, `squeal-${places.uid}`, "squeal-0123456789abcdef.sock"),
    );
    return {
      now: NOW,
      roots: ["alpha"],
      mtimes: { [sock.slice(base.length + 1)]: NOW - 60_000 },
      locks: [],
      locksAgain: [lockLine(1, 800, key(base, alpha.lockPath))],
    };
  },
};

/** Marks of a token no daemon has, while every daemon's token is known, and a parent cycle. */
const foreignMarks: HostCase = {
  name: "marks-of-no-daemon",
  build: (base) => {
    const alpha = oneDaemon(base);
    writeProcess(base, marked(1500, 1049, `${BETA_TOKEN}:vitest`));
    writeProcess(base, marked(1501, 1500, `${BETA_TOKEN}:vitest`));
    writeProcess(base, marked(1600, 1601, `${BETA_TOKEN}:slow:vitest`));
    writeProcess(base, marked(1601, 1600, `${BETA_TOKEN}:slow:vitest`));
    // Below a head of no daemon, unmarked; a daemon's child with no mark and no command line.
    writeProcess(base, child(1502, 1500));
    writeProcess(base, child(1700, 800));
    noCmdline(base, 1700);
    return {
      now: NOW,
      roots: ["alpha"],
      locks: [lockLine(1, 800, key(base, alpha.lockPath))],
    };
  },
};

/** One run while the slow tier's record is of an unknown format: its lane is unknown. */
const laneUnknown: HostCase = {
  name: "lane-unknown",
  build: (base) => {
    writeBase(base);
    const alpha = makeRepo(base, "alpha");
    writeProcess(base, daemonProcess({ pid: 800, root: alpha.root, lockPath: alpha.lockPath }));
    writeProcess(base, marked(1800, 800, `${ALPHA_TOKEN}:vitest`));
    writeStore(
      alpha,
      daemonRecord(alpha, { token: ALPHA_TOKEN, heartbeatAt: NOW - 5_000 }),
      (store) => {
        store.meta.set(worktreeMetaKey("slowTier", alpha.id), "42");
        run(store, alpha, "lone", STARTED_AT + 1_000, ["a"]);
      },
    );
    return { now: NOW, roots: ["alpha"], locks: [lockLine(1, 800, key(base, alpha.lockPath))] };
  },
};

/** D10: a platform that reads no marks (macOS): a daemon's children are its tests. */
const noMarks: HostCase = {
  name: "without-marks",
  build: (base) => {
    const alpha = oneDaemon(base);
    writeProcess(base, child(810, 800));
    writeProcess(base, child(811, 810));
    writeProcess(base, child(812, 800));
    noCmdline(base, 812);
    // No boot time: whether the recorded start is this daemon's cannot be told.
    put(base, "proc/stat", "cpu  1 0 0 1 0 0 0 0 0 0\n");
    return {
      now: NOW,
      roots: ["alpha"],
      locks: [lockLine(1, 800, key(base, alpha.lockPath))],
      withoutMarks: true,
    };
  },
};

/**
 * Daemons the other cases do not start: an Antigravity install's own plugin
 * with `--await-lock` last, whose row says it stopped serving, with a
 * harness record of an unknown format, no slow tier and a run of a file
 * that is no record; one by a relative root whose store has no row of its worktree;
 * one whose root is no repository.
 */
const daemonVariants: HostCase = {
  name: "daemon-variants",
  build: (base) => {
    writeBase(base);
    const alpha = makeRepo(base, "alpha");
    const gamma = makeRepo(base, "gamma");
    mkdirSync(join(base, "plain"), { recursive: true });
    writeProcess(base, {
      ...daemonProcess({ pid: 800, root: alpha.root, lockPath: alpha.lockPath }),
      cmdline: [
        "node",
        `${HOME}/.gemini/config/plugins/squeal/dist/cli/squeal.mjs`,
        "daemon",
        alpha.root,
        "--await-lock",
      ],
    });
    writeProcess(base, daemonProcess({ pid: 802, root: "rel", lockPath: gamma.lockPath }));
    writeProcess(base, daemonProcess({ pid: 803, root: join(base, "plain") }));
    writeStore(
      alpha,
      daemonRecord(alpha, { token: ALPHA_TOKEN, heartbeatAt: NOW - 5_000 }),
      (store) => {
        store.meta.set(worktreeMetaKey("harnessProcess", alpha.id), "[1]");
        store.meta.set(worktreeMetaKey("slowTier", alpha.id), "null");
        run(store, alpha, "odd-files", STARTED_AT + 1_000, ["a"]);
      },
    );
    const a = new DatabaseSync(alpha.storePath);
    a.exec("UPDATE worktrees SET daemon_socket = NULL");
    a.prepare("UPDATE runs SET test_files = ?").run(JSON.stringify(["x", file("a")]));
    a.close();
    writeStore(gamma, null);
    const g = new DatabaseSync(gamma.storePath);
    g.exec("DELETE FROM worktrees");
    g.close();
    return {
      now: NOW,
      roots: ["alpha", "gamma", "plain"],
      locks: [
        lockLine(1, 800, key(base, alpha.lockPath)),
        lockLine(2, 802, key(base, gamma.lockPath)),
      ],
    };
  },
};

const noTables: HostCase = {
  name: "store-without-tables",
  build: (base) => {
    oneDaemon(base);
    const beta = makeRepo(base, "beta");
    const db = new DatabaseSync(beta.storePath);
    db.exec("PRAGMA user_version = 99");
    db.close();
    // The header's SQLite version (offset 96) is the writer's: one value, whatever Node's SQLite.
    const header = readFileSync(beta.storePath);
    header.writeUInt32BE(3_045_001, 96);
    writeFileSync(beta.storePath, header);
    return { now: NOW, roots: ["alpha", "beta"], places: { commonDir: beta.commonDir }, locks: [] };
  },
};

const blindPermits: HostCase = {
  name: "without-locks-permits",
  build: (base) => {
    const alpha = oneDaemon(base);
    const user = `tmp/squeal-${process.getuid?.() ?? 1000}`;
    put(base, `${user}/pool.0.lock`);
    // With no runtime dir, sockets are only the temp dir's; whose it is, nobody's locks tell.
    const sock = `${user}/squeal-${alpha.id}.sock`;
    put(base, sock);
    // A store's -shm whose lock no key can find: its holders are unknown.
    put(base, `${rel(base, alpha.storePath)}-shm`);
    return {
      now: NOW,
      roots: ["alpha"],
      mtimes: { [sock]: NOW - 60_000 },
      locks: [],
      withoutLocks: true,
      places: { runtimeDir: null },
    };
  },
};

/**
 * Review wave-3b N2: the busy host read as another user, `places.uid` this
 * run's plus one with the fixture unchanged, so `discover` passes over
 * every Node process it owns (`discover.ts`, a row of another uid).
 */
const otherUser: HostCase = {
  name: "daemons-of-another-user",
  build: (base, places) => {
    const built = busy.build(base, places);
    return { ...built, places: { ...built.places, uid: places.uid + 1 } };
  },
};

/** Fixed socket names in one directory, created in reverse UTF-16 order on both sides. */
const socketOrder: HostCase = {
  name: "socket-name-order",
  build: (base) => {
    writeBase(base);
    const high = "run/squeal-fedcba9876543210.sock";
    const low = "run/squeal-0123456789abcdef.sock";
    put(base, high);
    put(base, low);
    return {
      now: NOW,
      roots: [],
      locks: [],
      ss: "",
      mtimes: { [high]: STARTED_AT, [low]: STARTED_AT - 86_400_000 },
      replayLast: low,
    };
  },
};

export const EDGE_CASES: readonly HostCase[] = [
  secondReading,
  foreignMarks,
  laneUnknown,
  noMarks,
  daemonVariants,
  noTables,
  blindPermits,
  otherUser,
  socketOrder,
];
