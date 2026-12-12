import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { recordDaemonUsed } from "../../../src/core/daemon/last-use.js";
import { recordVersion } from "../../../src/core/delivery/consumer-version.js";
import { recordHarness } from "../../../src/core/delivery/harness-process.js";
import type { PsPlaces } from "../../../src/core/ps/model.js";
import type { Store } from "../../../src/core/types/store.js";
import type { DaemonRecord } from "../../../src/core/types/store-records.js";
import {
  BOOT_SECONDS,
  type FixtureProcess,
  PROCESSES,
  startTicksOf,
  statLine,
  UPTIME_SECONDS,
  writeProcess,
} from "../../ps/fixture.js";
import {
  daemonProcess,
  daemonRecord,
  type FixtureRepo,
  lockLine,
  makeRepo,
  NODE,
  writeStore,
} from "../../ps/fixture-stores.js";

/*
 * Row 032-23: what the command cases share. `NOW` is the fixture `/proc`'s
 * own moment (boot plus uptime), so a process of `ageS` is that old at the
 * first sample. Every daemon's script lies under the host: `flags.ts`
 * checks its bundle and reads the plugin manifests beside it. Pids 1049
 * (systemd), 1200 (sshd) and 2 (a kernel thread) are `test/ps/fixture.ts`'s.
 */

export const NOW = (BOOT_SECONDS + UPTIME_SECONDS) * 1000;
export const MINUTE = 60_000;
export const BASE_PROCESSES = PROCESSES.filter((p) => [1049, 1200, 2].includes(p.pid));

/** A daemon's token: one per pid. */
export const tokenOf = (pid: number): string =>
  `00000000-0000-4000-8000-${String(pid).padStart(12, "0")}`;

/** When a daemon of `ageS` registered: 5 s after its process start, as a daemon does (D2). */
export const registeredAt = (ageS: number): number => NOW - ageS * 1000 + 5_000;

/** A file at `path` under `base`, its directories made; its absolute path. */
export function put(base: string, path: string, text = ""): string {
  const full = join(base, path);
  mkdirSync(dirname(full), { recursive: true });
  writeFileSync(full, text);
  return full;
}

export interface Serve {
  readonly pid: number;
  readonly repo: FixtureRepo;
  /** The script; default the installed Claude Code bundle of 0.1.235. */
  readonly script?: string;
  readonly ageS?: number;
  /** Its lock line in `/proc/locks` (default); `false`: it waits, blocked behind none. */
  readonly holds?: boolean;
  /** Its record's overrides; `null`: no record. */
  readonly record?: Partial<DaemonRecord> | null;
  /** Its last use (D9); default a minute ago; `null`: none recorded. */
  readonly used?: { readonly usedAt: number; readonly activeAt: number } | null;
  readonly fill?: (store: Store) => void;
  readonly process?: Partial<FixtureProcess>;
}

/** A fixture host under construction: its `/proc/locks` lines and the mtimes its output shows. */
export class Host {
  readonly locks: string[] = [];
  readonly mtimes: Record<string, number> = {};
  readonly user: string;

  constructor(
    readonly base: string,
    readonly places: PsPlaces,
  ) {
    for (const p of BASE_PROCESSES) writeProcess(base, p);
    this.user = this.rel(join(places.tempDir, `squeal-${places.uid}`));
  }

  rel(path: string): string {
    return relative(this.base, path);
  }

  /** `{key:<path>}`, which the runner resolves to the file's lock key. */
  key(path: string): string {
    return `{key:${this.rel(path)}}`;
  }

  /** A main worktree `<base>/<name>` with its lock file. */
  repo(name: string): FixtureRepo {
    return makeRepo(this.base, name);
  }

  /** The script of an install in `harness`'s plugin cache, its bundle on disk. */
  script(harness: "claude" | "codex", version: string, marketplace = "hearsay"): string {
    const path = `home/.${harness}/plugins/cache/${marketplace}/squeal/${version}/dist/cli/squeal.mjs`;
    return put(this.base, path, "// squeal\n");
  }

  /** Claude Code's `installed_plugins.json` naming `version` at user scope. */
  claudeInstalls(version: string): void {
    const plugins = { "squeal@hearsay": [{ scope: "user", version }] };
    put(this.base, "home/.claude/plugins/installed_plugins.json", JSON.stringify({ plugins }));
  }

  process(...processes: FixtureProcess[]): void {
    for (const p of processes) writeProcess(this.base, p);
  }

  /** A file under the host; with `mtime`, its mtime is pinned. */
  file(path: string, text = "", mtime?: number): string {
    const full = put(this.base, path, text);
    if (mtime !== undefined) this.mtimes[path] = mtime;
    return full;
  }

  lock(pid: number, path: string, blocked = false): void {
    this.locks.push(lockLine(this.locks.length + 1, pid, this.key(path), blocked));
  }

  /** Daemon `pid` of `repo`: its process, its held lock and its store row with a record. */
  serve(o: Serve): FixtureProcess {
    const ageS = o.ageS ?? 600;
    const p: FixtureProcess = {
      ...daemonProcess({
        pid: o.pid,
        root: o.repo.root,
        lockPath: o.repo.lockPath,
        script: o.script ?? this.script("claude", "0.1.235"),
        ageS,
      }),
      ...o.process,
    };
    writeProcess(this.base, p);
    if (o.holds !== false) this.lock(o.pid, o.repo.lockPath);
    const record =
      o.record === null
        ? null
        : daemonRecord(o.repo, {
            startedAt: registeredAt(ageS),
            heartbeatAt: NOW - 2_000,
            token: tokenOf(o.pid),
            ...o.record,
          });
    writeStore(o.repo, record, (store) => {
      const used = o.used === undefined ? { usedAt: NOW - MINUTE, activeAt: NOW - MINUTE } : o.used;
      if (used !== null) recordDaemonUsed(store, o.repo.id, used);
      o.fill?.(store);
    });
    return p;
  }
}

/** A consumer of `repo` registered at `at`, with its harness process and version. */
export function consumer(
  store: Store,
  repo: FixtureRepo,
  sessionId: string,
  o: {
    readonly harness?: FixtureProcess | { readonly pid: number; readonly startTicks: number };
    readonly namespace?: string;
    readonly version?: string;
    readonly at?: number;
  } = {},
): void {
  const c = { worktreeId: repo.id, sessionId, agentId: "main" };
  store.consumers.register(c, o.at ?? NOW - 10 * MINUTE);
  const h = o.harness;
  if (h !== undefined)
    recordHarness(store, c, {
      pid: h.pid,
      startTime: "startTicks" in h ? h.startTicks : startTicksOf(h),
      pidNamespace: o.namespace ?? "pid:[4026531836]",
    });
  if (o.version !== undefined) recordVersion(store, c, o.version);
}

/** A process of the host's user: no mark, not Node. */
export function plain(
  pid: number,
  ppid: number,
  over: Partial<FixtureProcess> = {},
): FixtureProcess {
  return {
    pid,
    ppid,
    pgid: pid,
    comm: "bash",
    nice: 0,
    ageS: 600,
    lifeCpuPct: 1,
    cmdline: ["bash"],
    environ: {},
    memoryKb: { anon: 3_000, shmem: 0, swap: 0 },
    ...over,
  };
}

/** A Vitest fork worker of `ppid`, its mark `mark`. */
export function forkWorker(
  pid: number,
  ppid: number,
  mark: string | null,
  over: Partial<FixtureProcess> = {},
): FixtureProcess {
  return {
    pid,
    ppid,
    pgid: ppid,
    comm: "MainThread",
    nice: 10,
    ageS: 240,
    lifeCpuPct: 5,
    cmdline: [NODE, "/work/alpha/node_modules/vitest/dist/workers/forks.js"],
    environ: mark === null ? {} : { SQUEAL_DAEMON_CHILD: mark, NODE_ENV: "test" },
    memoryKb: { anon: 150_000, shmem: 10_000, swap: 2_000 },
    ...over,
  };
}

/** A test's child without a mark: a `git` its test ran. */
export function gitChild(pid: number, ppid: number): FixtureProcess {
  return plain(pid, ppid, {
    pgid: ppid,
    comm: "git",
    nice: 10,
    ageS: 2,
    lifeCpuPct: 50,
    cmdline: ["git", "status"],
    memoryKb: { anon: 4_000, shmem: 0, swap: 0 },
  });
}

/** A slot waiter of a session: `node <bundle>/dist/waiter.mjs`. */
export function waiter(pid: number, ppid: number): FixtureProcess {
  return plain(pid, ppid, {
    comm: "node",
    cmdline: [NODE, "/work/.claude/plugins/cache/hearsay/squeal/0.1.240/dist/waiter.mjs"],
  });
}

/** `p` with `ticks` more CPU ticks, its `stat` rewritten, as at the window's end. */
export function addTicks(base: string, p: FixtureProcess, ticks: number, childTicks = 0): void {
  const total = Math.round(p.lifeCpuPct * p.ageS) + ticks;
  const later = { ...p, lifeCpuPct: total / p.ageS, childTicks };
  writeFileSync(join(base, "proc", String(p.pid), "stat"), statLine(later));
}

/** `/proc/stat` with the CPU times `busy` and `idle`, summed over every CPU; `btime` unless `boot` is false. */
export function writeCpuTimes(base: string, busy: number, idle: number, boot = true): void {
  writeFileSync(
    join(base, "proc", "stat"),
    [
      `cpu  ${busy} 0 0 ${idle} 0 0 0 0 0 0`,
      "intr 1 2 3",
      ...(boot ? [`btime ${BOOT_SECONDS}`] : []),
      "",
    ].join("\n"),
  );
}

/** Removes process `pid`'s directory: it ended. */
export function endProcess(base: string, pid: number): void {
  rmSync(join(base, "proc", String(pid)), { recursive: true, force: true });
}

/** A `squeal.config.json` at `root`. */
export function config(root: string, value: object): void {
  writeFileSync(join(root, "squeal.config.json"), JSON.stringify(value));
}
