import { mkdirSync } from "node:fs";
import { join } from "node:path";
import type { PsPlaces } from "../../../src/core/ps/model.js";
import type { FixtureRepo } from "../../ps/fixture-stores.js";
import { Host, plain } from "./common.js";
import type { Built, SnapshotCase } from "./host.js";

/*
 * Row 032-23: `psCommand`'s own branches (`src/cli/ps.ts`): a usage error,
 * a platform it does not cover, `--repo` outside a repository, `--locks` on
 * macOS, the write locks of `--locks` (`locks.ts`), and a source whose
 * process table cannot be read. `alpha` is the current repository of the
 * lock cases; `beta` and `gamma` are served by daemons; `delta`'s daemon
 * has a relative root, so no common dir.
 */

const LONG = `${"word ".repeat(40)}\n\t  ${"tail ".repeat(10)}`;

/** An empty host: the command stops before it reads one. */
const bare = (base: string): Built => ({ cwd: base, roots: [], locks: [] });

/** Three served repositories and the processes on their stores' write locks. */
function lockHost(base: string, places: PsPlaces): Built & { alpha: FixtureRepo } {
  const h = new Host(base, places);
  const [alpha, beta, gamma] = ["alpha", "beta", "gamma"].map((n) => h.repo(n)) as [
    FixtureRepo,
    FixtureRepo,
    FixtureRepo,
  ];
  for (const [i, r] of [alpha, beta, gamma].entries()) h.serve({ pid: 800 + i, repo: r });
  mkdirSync(join(base, "delta"));
  h.process({
    ...plain(804, 1049, { comm: "MainThread" }),
    cmdline: ["node", h.script("claude", "0.1.235"), "daemon", "delta"],
  });
  const hook = (pid: number, cmdline: string[]) =>
    h.process(plain(pid, 1049, { comm: "node", ageS: 10, cmdline }));
  hook(900, ["node", "/work/squeal.mjs", "hook", "post-tool-use", LONG]);
  hook(901, ["/usr/bin/sqlite3", "/tmp/x/script.mts", "/rel/a.js", "plain"]);
  hook(902, ["node", "-e", "  "]);
  hook(903, ["node", `a${"\u{1F600}".repeat(100)}`]);
  hook(904, []);
  const shm = (r: FixtureRepo, file = "store.sqlite") =>
    h.rel(h.file(`${h.rel(r.commonDir)}/squeal/${file}-shm`));
  const alphaShm = shm(alpha);
  h.file(`${h.rel(alpha.commonDir)}/squeal/code.sqlite`);
  const alphaCode = shm(alpha, "code.sqlite");
  const betaShm = shm(beta);
  const lockFiles = [...h.locks];
  return {
    alpha,
    cwd: alpha.root,
    roots: ["alpha", "beta", "gamma"],
    locks: [
      ...lockFiles,
      `10: POSIX  ADVISORY  WRITE 800 {key:${alphaShm}} 120 120`,
      `11: -> POSIX  ADVISORY  WRITE 900 {key:${alphaShm}} 120 120`,
      `12: POSIX  ADVISORY  READ 901 {key:${alphaShm}} 120 120`,
      `13: POSIX  ADVISORY  WRITE 902 {key:${alphaShm}} 0 119`,
      `14: OFDLCK ADVISORY  WRITE -1 {key:${alphaShm}} 120 120`,
      `15: POSIX  ADVISORY  WRITE 903 {key:${alphaShm}} 121 EOF`,
      `16: -> POSIX  ADVISORY  WRITE 901 {key:${alphaCode}} 100 EOF`,
      `17: -> POSIX  ADVISORY  WRITE 903 {key:${alphaCode}} 120 120`,
      `18: POSIX  ADVISORY  WRITE 950 00:99:{ino:${betaShm}} 0 EOF`,
      `19: POSIX  ADVISORY  WRITE 904 {key:${alphaShm}} 100 EOF`,
    ],
  };
}

export const COMMAND_CASES: readonly SnapshotCase[] = [
  { name: "unknown-option", argv: ["--json", "--bogus"], build: bare },
  { name: "locks-with-full", argv: ["--locks", "--full"], build: bare },
  { name: "win32-not-covered", argv: ["--json"], platform: "win32", build: bare },
  {
    name: "repo-outside-repository",
    argv: ["--repo", "--json"],
    build: (base) => {
      mkdirSync(join(base, "nowhere"));
      return { ...bare(base), cwd: join(base, "nowhere") };
    },
  },
  {
    name: "locks-on-darwin",
    argv: ["--locks", "--json"],
    platform: "darwin",
    build: (base, places) => lockHost(base, places),
  },
  { name: "locks-json", argv: ["--locks", "--json"], build: lockHost },
  { name: "locks-repo-json", argv: ["--locks", "--repo", "--json"], build: lockHost },
  {
    name: "locks-unread-outside-repository",
    argv: ["--locks", "--json"],
    build: (base, places) => ({ ...lockHost(base, places), cwd: base, locks: null }),
  },
  {
    name: "locks-table-fails",
    argv: ["--locks", "--json"],
    build: (base, places) => ({ ...lockHost(base, places), tableFails: true }),
  },
  {
    name: "locks-repo-table-fails",
    argv: ["--locks", "--repo", "--json"],
    build: (base, places) => ({ ...lockHost(base, places), tableFails: true }),
  },
  {
    name: "no-snapshot",
    argv: ["--json"],
    build: (base, places) => ({ ...lockHost(base, places), tableFails: true }),
  },
  {
    name: "snapshot-of-lock-host",
    argv: ["--json"],
    build: (base, places) => ({ ...lockHost(base, places), cwd: base }),
  },
];
