import { mkdirSync, symlinkSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { writeProcess } from "../../ps/fixture.js";
import { lockLine, makeRepo } from "../../ps/fixture-stores.js";
import { type HostCase, put } from "./host.js";
import { oneDaemon } from "./host-cases.js";
import { BETA_TOKEN, key, NOW } from "./host-common.js";

/*
 * Row 032-20: host cases for the branches the others leave: a daemon's lock
 * seen only in the window's second reading (its socket's holder is named
 * then), a socket link whose target is gone, marks of a token no daemon
 * has with a parent cycle among them, a store with no tables, and permit files on a
 * source without locks.
 */

const marked = (pid: number, ppid: number, mark: string) => ({
  pid,
  ppid,
  pgid: pid,
  comm: "node",
  nice: 0,
  ageS: 40,
  lifeCpuPct: 1,
  cmdline: ["node", `w${pid}`],
  environ: { SQUEAL_DAEMON_CHILD: mark },
});

const secondReading: HostCase = {
  name: "second-reading-and-edges",
  build: (base) => {
    const alpha = oneDaemon(base);
    const sock = put(base, `run/squeal-${alpha.id}.sock`);
    mkdirSync(join(base, "run"), { recursive: true });
    symlinkSync(join(base, "run", "gone"), join(base, "run", "squeal-0123456789abcdef.sock"));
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
    return {
      now: NOW,
      roots: ["alpha"],
      locks: [lockLine(1, 800, key(base, alpha.lockPath))],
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
    return { now: NOW, roots: ["alpha", "beta"], places: { commonDir: beta.commonDir }, locks: [] };
  },
};

const blindPermits: HostCase = {
  name: "without-locks-permits",
  build: (base) => {
    oneDaemon(base);
    put(base, `tmp/squeal-${process.getuid?.() ?? 1000}/pool.0.lock`);
    return { now: NOW, roots: ["alpha"], locks: [], withoutLocks: true };
  },
};

export const EDGE_CASES: readonly HostCase[] = [
  secondReading,
  foreignMarks,
  noTables,
  blindPermits,
];
