import { writeProcess } from "../../ps/fixture.js";
import {
  daemonProcess,
  daemonRecord,
  type FixtureRepo,
  lockLine,
  makeRepo,
  NODE,
  writeStore,
} from "../../ps/fixture-stores.js";
import { type HostCase, hostLine, put } from "./host.js";
import { key, NOW, rel, writeBase } from "./host-common.js";

/*
 * Row 032-20: the write locks of `squeal ps --locks` (`locks.ts`, spec 021
 * D5), host cases whose stores have `-shm` files and `/proc/locks` lines on
 * byte 120. `alpha` is the current repository; `beta` and `gamma` are
 * served by daemons. Every host case also records `readLocks` and
 * `renderLocks` (`host.ts`).
 */

const HOOK = "/home/user/.claude/plugins/cache/hearsay/squeal/0.1.235/dist/cli/squeal.mjs";
const LONG = `${"word ".repeat(40)}\n\t  ${"tail ".repeat(10)}`;

function served(base: string): readonly [FixtureRepo, FixtureRepo, FixtureRepo] {
  writeBase(base);
  const repos = ["alpha", "beta", "gamma"].map((n) => makeRepo(base, n)) as [
    FixtureRepo,
    FixtureRepo,
    FixtureRepo,
  ];
  for (const [i, r] of repos.entries()) {
    writeProcess(base, daemonProcess({ pid: 800 + i, root: r.root, lockPath: r.lockPath }));
    writeStore(r, daemonRecord(r));
  }
  return repos;
}

function writers(base: string): void {
  const hook = (pid: number, args: string[]) =>
    writeProcess(base, {
      pid,
      ppid: 1049,
      pgid: pid,
      comm: "node",
      nice: 0,
      ageS: 10,
      lifeCpuPct: 1,
      cmdline: args,
    });
  hook(900, [NODE, HOOK, "hook", "post-tool-use", LONG]);
  hook(901, ["/usr/bin/sqlite3", "/tmp/x/script.mts", "/rel/a.js", "plain"]);
  hook(902, ["node", "-e", "  "]);
  // A cut inside a surrogate pair leaves its high half.
  hook(903, [NODE, `a${"\u{1F600}".repeat(100)}`]);
  // An empty command line.
  hook(904, []);
}

const held: HostCase = {
  name: "store-write-locks",
  build: (base) => {
    const [alpha, beta, gamma] = served(base);
    writers(base);
    const shm = (r: FixtureRepo, file = "store.sqlite") =>
      rel(base, put(base, `${rel(base, r.commonDir)}/squeal/${file}-shm`));
    const alphaShm = shm(alpha);
    put(base, `${rel(base, alpha.commonDir)}/squeal/code.sqlite`);
    const alphaCode = shm(alpha, "code.sqlite");
    const betaShm = shm(beta);
    const lockFiles = [alpha, beta, gamma].map((r, i) =>
      lockLine(i + 1, 800 + i, key(base, r.lockPath)),
    );
    return {
      now: NOW,
      roots: ["alpha", "beta", "gamma"],
      places: { commonDir: alpha.commonDir },
      locks: [
        ...lockFiles,
        `10: POSIX  ADVISORY  WRITE 800 {key:${alphaShm}} 120 120`,
        `11: -> POSIX  ADVISORY  WRITE 900 {key:${alphaShm}} 120 120`,
        `11: -> POSIX  ADVISORY  WRITE 900 {key:${alphaShm}} 120 120`,
        `12: POSIX  ADVISORY  READ 901 {key:${alphaShm}} 120 120`,
        `13: POSIX  ADVISORY  WRITE 902 {key:${alphaShm}} 0 119`,
        `14: OFDLCK ADVISORY  WRITE -1 {key:${alphaShm}} 120 120`,
        `15: FLOCK  ADVISORY  WRITE 903 {key:${alphaShm}} 0 EOF`,
        `16: POSIX  ADVISORY  WRITE 903 {key:${alphaShm}} 121 EOF`,
        `17: -> POSIX  ADVISORY  WRITE 901 {key:${alphaCode}} 100 EOF`,
        `18: -> POSIX  ADVISORY  WRITE 903 {key:${alphaCode}} 120 120`,
        // Another device, the same inode: matched by the inode, as overlayfs shows it.
        `19: POSIX  ADVISORY  WRITE 950 00:99:{ino:${betaShm}} 0 EOF`,
        `20: POSIX  ADVISORY  WRITE 950 00:98:{ino:${betaShm}} 120 EOF`,
        `21: POSIX  ADVISORY  WRITE 902 01:02:3 120 EOF`,
        `22: POSIX  ADVISORY  WRITE 904 {key:${alphaShm}} 100 EOF`,
      ],
      locksAgain: lockFiles,
    };
  },
};

const unread: HostCase = {
  name: "store-write-locks-unread",
  build: (base) => {
    const [alpha] = served(base);
    put(base, `${rel(base, alpha.commonDir)}/squeal/store.sqlite-shm`);
    return {
      now: NOW,
      roots: ["alpha", "beta", "gamma"],
      places: { commonDir: alpha.commonDir },
      locks: null,
    };
  },
};

const empty: HostCase = {
  name: "no-store-to-show",
  build: (base) => {
    writeBase(base);
    return { now: NOW, roots: [], locks: [] };
  },
};

export const lockLines = (): object[] => [held, unread, empty].map(hostLine);
