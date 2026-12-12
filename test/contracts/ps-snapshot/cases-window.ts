import { rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import type { PsPlaces } from "../../../src/core/ps/model.js";
import { daemonProcess, type FixtureRepo } from "../../ps/fixture-stores.js";
import {
  addTicks,
  config,
  endProcess,
  forkWorker,
  gitChild,
  Host,
  plain,
  tokenOf,
  writeCpuTimes,
} from "./common.js";
import { type Built, envUnder, type SnapshotCase } from "./host.js";

/*
 * Row 032-23: the window (`snapshot.ts`) and what the host's files let the
 * snapshot read. The small host has one daemon, its test process 900 with
 * a `git` 901 that ends in the window (900 waited for it), and a process
 * whose mark names no daemon, two minutes old. Its variants move the fake
 * clocks (a sub-second window, a first sample that took longer than the
 * window), lose a `/proc/locks` reading, the marks, the boot time or the
 * host's own files, and read a home with a trailing slash.
 */

/** One daemon, its test process, and a process whose mark names no daemon, two minutes old. */
export function smallHost(
  base: string,
  places: PsPlaces,
): Built & { readonly h: Host; readonly alpha: FixtureRepo } {
  const h = new Host(base, places);
  h.claudeInstalls("0.1.235");
  const alpha = h.repo("alpha");
  const d800 = h.serve({ pid: 800, repo: alpha });
  const d900 = forkWorker(900, 800, `${tokenOf(800)}:vitest`);
  h.process(
    d900,
    gitChild(901, 900),
    plain(980, 1049, {
      comm: "node",
      ageS: 120,
      environ: { SQUEAL_DAEMON_CHILD: "ffffffff-0000-4000-8000-000000000000:vitest" },
    }),
  );
  return {
    h,
    alpha,
    cwd: alpha.root,
    roots: ["alpha"],
    locks: h.locks,
    mtimes: h.mtimes,
    during: () => {
      addTicks(base, d800, 10);
      addTicks(base, d900, 30, 200);
      endProcess(base, 901);
      return undefined;
    },
  };
}

/**
 * The small host, with a second daemon of `alpha` that waits for its lock,
 * a daemon outside every plugin cache whose root is under the temp directory
 * (one past an hour, one in its first, which ends in the window), a second
 * `git` of 900 that ends, and two escaped processes past `runner.timeoutMs`;
 * `/proc/stat` without `btime` unless `boot`.
 */
function crowdedHost(base: string, places: PsPlaces, boot: boolean): Built {
  const built = smallHost(base, places);
  const { h, alpha } = built;
  config(alpha.root, { runner: { timeoutMs: 1_000 } });
  const script = h.script("claude", "0.1.235");
  h.process(daemonProcess({ pid: 801, root: alpha.root, lockPath: alpha.lockPath, script }));
  h.lock(801, alpha.lockPath, true);
  const test = h.file("node_modules/.cache/squeal-test/dist/cli/squeal.mjs");
  h.serve({ pid: 830, repo: h.repo("tmp/squeal-test-repo"), script: test, ageS: 7_200 });
  h.serve({ pid: 831, repo: h.repo("tmp/squeal-young-repo"), script: test, ageS: 600 });
  const escaped = (pid: number) =>
    plain(pid, 1049, {
      comm: "chrome",
      ageS: 300,
      environ: { SQUEAL_DAEMON_CHILD: `${tokenOf(800)}:slow:vitest` },
    });
  h.process(gitChild(904, 900), escaped(950), escaped(951));
  writeCpuTimes(base, 11_600_000, 3_400_000, boot);
  return {
    ...built,
    roots: ["alpha", "tmp/squeal-test-repo", "tmp/squeal-young-repo"],
    locks: h.locks,
    during: () => {
      built.during?.();
      endProcess(base, 904);
      endProcess(base, 831);
      return undefined;
    },
  };
}

/** The small host whose `/proc` has no load, pressure or memory files. */
function hostUnread(base: string, places: PsPlaces): Built {
  const built = smallHost(base, places);
  for (const f of ["loadavg", "pressure/cpu", "pressure/memory", "meminfo"])
    rmSync(join(base, "proc", f));
  return built;
}

/**
 * The small host whose CPUs were all idle in the window, with no memory in
 * use; a second `git` 905 of 900 ends, and 900's children's times grew past
 * both.
 */
function hostIdle(base: string, places: PsPlaces): Built {
  const built = smallHost(base, places);
  writeFileSync(
    join(base, "proc", "meminfo"),
    "MemTotal:       49223972 kB\nMemAvailable:   49223972 kB\nSwapTotal:       4194300 kB\nSwapFree:        4194300 kB\n",
  );
  writeCpuTimes(base, 11_600_000, 3_400_000);
  built.h.process(gitChild(905, 900));
  return {
    ...built,
    during: () => {
      built.during?.();
      endProcess(base, 905);
      addTicks(base, forkWorker(900, 800, `${tokenOf(800)}:vitest`), 30, 900);
      writeCpuTimes(base, 11_600_000, 3_401_600);
      return undefined;
    },
  };
}

/** The small host whose test process 900 shows no children's times for the two `git`s that end. */
function reaperUnknown(base: string, places: PsPlaces): Built {
  const built = smallHost(base, places);
  built.h.process(gitChild(905, 900));
  return {
    ...built,
    during: () => {
      built.during?.();
      addTicks(base, forkWorker(900, 800, `${tokenOf(800)}:vitest`), 30, 0);
      endProcess(base, 905);
      return undefined;
    },
  };
}

export const WINDOW_CASES: readonly SnapshotCase[] = [
  { name: "window-orphan-claimed", argv: ["--json"], build: smallHost },
  {
    name: "window-sub-second",
    argv: ["--json"],
    build: (base, places) => ({ ...smallHost(base, places), clock: { window: 500 } }),
  },
  {
    name: "window-wait-asks-zero",
    argv: ["--json"],
    build: (base, places) => ({
      ...smallHost(base, places),
      clock: { start: 5_000, elapsed: 2_500 },
    }),
  },
  {
    name: "window-no-boot-time",
    argv: ["--json"],
    build: (base, places) => {
      const built = smallHost(base, places);
      writeCpuTimes(base, 11_600_000, 3_400_000, false);
      return built;
    },
  },
  {
    name: "crowded-no-boot-time",
    argv: ["--json"],
    build: (base, places) => crowdedHost(base, places, false),
  },
  {
    name: "crowded-with-boot-time",
    argv: ["--json"],
    build: (base, places) => crowdedHost(base, places, true),
  },
  {
    name: "crowded-without-locks",
    argv: ["--json"],
    build: (base, places) => ({ ...crowdedHost(base, places, true), withoutLocks: true }),
  },
  {
    name: "second-locks-reading-missing",
    argv: ["--json"],
    build: (base, places) => ({ ...smallHost(base, places), locksAgain: null }),
  },
  {
    name: "first-locks-reading-missing",
    argv: ["--json"],
    build: (base, places) => {
      const built = smallHost(base, places);
      return { ...built, locks: null, locksAgain: built.locks };
    },
  },
  {
    name: "without-marks",
    argv: ["--json"],
    build: (base, places) => ({ ...smallHost(base, places), withoutMarks: true }),
  },
  { name: "host-files-unread", argv: ["--json"], build: hostUnread },
  { name: "host-idle-window", argv: ["--json"], build: hostIdle },
  { name: "window-reaper-unknown", argv: ["--json"], build: reaperUnknown },
  {
    name: "window-one-reaper-unknown",
    argv: ["--json"],
    build: (base, places) => {
      const built = smallHost(base, places);
      return {
        ...built,
        during: () => {
          built.during?.();
          addTicks(base, forkWorker(900, 800, `${tokenOf(800)}:vitest`), 30, 0);
          return undefined;
        },
      };
    },
  },
  {
    name: "home-with-trailing-slash",
    argv: ["--json"],
    build: (base, places) => ({
      ...smallHost(base, places),
      env: { ...envUnder(base), HOME: `${join(base, "home")}/` },
    }),
  },
];
