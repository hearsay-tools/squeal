import { mkdirSync, readdirSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { execMarkId, writeExecMark } from "../../src/core/capacity/marks.js";
import { flag } from "../../src/core/ps/flags.js";
import type { PsPlaces } from "../../src/core/ps/model.js";
import { takeSnapshot } from "../../src/core/ps/snapshot.js";
import { addCommandHold, type CommandHoldEntry } from "../../src/core/scheduler/hold-rows.js";
import type { Store } from "../../src/core/types/store.js";
import { type FixtureProcess, startTicksOf } from "./fixture.js";
import { fakeWindow, NOW, type SnapshotHost, snapshotHost } from "./fixture-snapshot.js";
import {
  daemonRecord,
  type FixtureRepo,
  HOME,
  lockLine,
  makeRepo,
  NODE,
  PID_NAMESPACE,
  writeLocks,
  writeProcesses,
} from "./fixture-stores.js";

/*
 * Spec 030 D6.1 (row 030-05): `squeal ps` lists each `squeal exec` and
 * `squeal hold` that runs now, from its worktree store's `commandHold` entry
 * and its live exec mark, with its placement as recorded, its host permit
 * from `/proc/locks`, and a local one's processes measured and counted in
 * Squeal's totals. None of them is ever flagged as a leftover.
 */

const MINUTE = 60_000;
const KB = 1024;
const SCRIPT = `${HOME}/.claude/plugins/cache/hearsay/squeal/0.1.778/dist/cli/squeal.mjs`;

let host: SnapshotHost;
let alpha: FixtureRepo;
let beta: FixtureRepo;
let pool: string;

beforeEach(() => {
  host = snapshotHost();
  alpha = makeRepo(host.base, "alpha");
  beta = makeRepo(host.base, "beta");
  pool = join(host.places.runtimeDir ?? "", "squeal");
  mkdirSync(pool, { recursive: true });
});

afterEach(() => {
  vi.restoreAllMocks();
  rmSync(host.base, { recursive: true, force: true });
});

function proc(pid: number, ppid: number, comm: string, cmdline: string[], anonKb: number) {
  const p: FixtureProcess = {
    pid,
    ppid,
    pgid: pid,
    comm,
    nice: 0,
    ageS: 120,
    lifeCpuPct: 10,
    cmdline,
    memoryKb: { anon: anonKb, shmem: 0, swap: 0 },
  };
  writeProcesses(host, [p]);
  return p;
}

const harness = (p: FixtureProcess) => ({
  pid: p.pid,
  startTime: startTicksOf(p),
  pidNamespace: PID_NAMESPACE,
});

function entry(over: Partial<CommandHoldEntry>): CommandHoldEntry {
  return {
    token: "token-a",
    since: NOW - MINUTE,
    until: NOW + 10 * MINUTE,
    command: "pnpm test",
    wrapper: null,
    child: null,
    ...over,
  };
}

/** Serves daemon `pid` of `repo` with `entries` as its command holds, and writes every held lock. */
function serve(pid: number, repo: FixtureRepo, entries: readonly CommandHoldEntry[]): void {
  host.serve(pid, repo, {
    record: daemonRecord(repo),
    fill: (store: Store) => {
      for (const e of entries) addCommandHold(store, repo.id, e);
    },
  });
}

/** `/proc/locks`: the daemons' locks, and `permits` as `[pid, pool.<i>.lock]`. */
function locks(daemons: readonly [number, FixtureRepo][], permits: readonly [number, number][]) {
  const lines = daemons.map(([pid, repo], i) =>
    lockLine(i + 1, pid, host.source.fileKey(repo.lockPath) ?? ""),
  );
  for (const [pid, index] of permits) {
    const path = join(pool, `pool.${index}.lock`);
    writeFileSync(path, "");
    lines.push(lockLine(lines.length + 1, pid, host.source.fileKey(path) ?? ""));
  }
  writeLocks(host, lines);
}

function execMark(token: string, pid: number, worktreeId: string, permitIndex: number | null) {
  writeExecMark(pool, token, {
    id: execMarkId(token),
    want: 1,
    grant: permitIndex === null ? 0 : 1,
    since: NOW,
    cores: 1,
    exec: { pid, permitIndex, worktreeId, command: "pnpm test" },
  });
}

async function snap(places: PsPlaces = host.places, repo = false) {
  const window = fakeWindow();
  return takeSnapshot({
    source: host.source,
    places,
    flag,
    full: false,
    repo,
    sampleMs: 2_000,
    now: window.now,
    wait: window.wait,
  });
}

/** A local `squeal exec` in alpha: wrapper 7000, its command 7001 and the command's child 7002. */
function localExec(): CommandHoldEntry {
  const wrapper = proc(
    7000,
    1049,
    "MainThread",
    [NODE, SCRIPT, "exec", "--", "pnpm", "test"],
    50_000,
  );
  const child = proc(7001, 7000, "pnpm", ["pnpm", "test"], 30_000);
  proc(7002, 7001, "MainThread", [NODE, "vitest"], 200_000);
  return entry({ wrapper: harness(wrapper), child: harness(child), placement: "local" });
}

describe("squeal ps lists the held commands (spec 030 D6.1)", () => {
  test("a local exec: its worktree, permit, measured tree and the hold's time left", async () => {
    serve(800, alpha, [localExec()]);
    locks([[800, alpha]], [[7000, 2]]);
    execMark("token-a", 7000, alpha.id, 2);
    const shape = await snap();
    expect(shape.heldCommands).toEqual([
      {
        root: alpha.root,
        worktreeId: alpha.id,
        command: "pnpm test",
        placement: "local",
        remoteMachineId: null,
        pid: 7001,
        wrapperPid: 7000,
        cpuPct: expect.any(Number),
        privateBytes: (50_000 + 30_000 + 200_000) * KB,
        swapBytes: 0,
        permitIndex: 2,
        until: NOW + 10 * MINUTE,
        remainingMs: 10 * MINUTE,
      },
    ]);
    // Squeal's totals: the daemon's 100 MB and the command's tree, once each.
    expect(shape.squeal.privateBytes).toBe((100_000 + 280_000) * KB);
    // Its wrapper holds a pool permit and is no daemon, but is no leftover.
    expect(shape.orphans).toEqual([]);
    // Its live exec mark is no stale pool mark.
    expect(shape.files).toEqual([]);
  });

  test("the permit comes from /proc/locks when no mark names it", async () => {
    serve(800, alpha, [localExec()]);
    locks([[800, alpha]], [[7000, 5]]);
    const [held] = (await snap()).heldCommands ?? [];
    expect(held?.permitIndex).toBe(5);
  });

  test("a remote exec: its machine, no local permit, and no local CPU or memory in the totals", async () => {
    const wrapper = proc(7100, 1049, "MainThread", [NODE, SCRIPT, "exec", "--", "pytest"], 50_000);
    const ssh = proc(7101, 7100, "ssh", ["ssh", "m-1", "pytest"], 9_000);
    serve(900, beta, [
      entry({
        command: "pytest",
        wrapper: harness(wrapper),
        child: harness(ssh),
        placement: "remote",
        remoteMachineId: "m-1",
      }),
    ]);
    locks([[900, beta]], []);
    const shape = await snap();
    expect(shape.heldCommands).toEqual([
      expect.objectContaining({
        command: "pytest",
        placement: "remote",
        remoteMachineId: "m-1",
        pid: 7101,
        wrapperPid: 7100,
        cpuPct: null,
        privateBytes: null,
        swapBytes: null,
        permitIndex: null,
      }),
    ]);
    expect(shape.squeal.privateBytes).toBe(100_000 * KB);
  });

  test("a command whose processes are gone, or whose bound passed, holds nothing and is not listed", async () => {
    const wrapper = proc(7300, 1049, "MainThread", [NODE, SCRIPT, "hold", "--", "make"], 1_000);
    serve(800, alpha, [
      // Its wrapper's pid now names another process: another start time.
      entry({ token: "gone", wrapper: { ...harness(wrapper), startTime: 1 }, placement: "local" }),
      entry({ token: "expired", wrapper: harness(wrapper), until: NOW - 1, placement: "local" }),
    ]);
    locks([[800, alpha]], []);
    expect((await snap()).heldCommands).toEqual([]);
  });

  test("placement is the recorded one: no mark never makes a command remote", async () => {
    const wrapper = proc(7400, 1049, "MainThread", [NODE, SCRIPT, "exec", "--", "make"], 1_000);
    serve(800, alpha, [entry({ command: "make", wrapper: harness(wrapper) })]);
    locks([[800, alpha]], []);
    const [held] = (await snap()).heldCommands ?? [];
    expect(held).toEqual(
      expect.objectContaining({ placement: null, remoteMachineId: null, permitIndex: null }),
    );
    // Its processes are this host's, so they are measured.
    expect(held?.privateBytes).toBe(1_000 * KB);
  });

  test("a live exec mark with no store entry (a hold with no store) is a local held command", async () => {
    serve(800, alpha, []);
    proc(7500, 1049, "MainThread", [NODE, SCRIPT, "hold", "--", "pnpm", "test"], 4_000);
    locks([[800, alpha]], [[7500, 1]]);
    execMark("token-b", 7500, "00000000deadbeef", 1);
    const shape = await snap();
    expect(shape.heldCommands).toEqual([
      expect.objectContaining({
        root: null,
        worktreeId: "00000000deadbeef",
        placement: "local",
        pid: 7500,
        wrapperPid: 7500,
        permitIndex: 1,
        until: null,
        remainingMs: null,
        privateBytes: 4_000 * KB,
      }),
    ]);
    expect(shape.orphans).toEqual([]);
  });

  test("an expired exec mark is a stale pool mark, and names no held command", async () => {
    serve(800, alpha, []);
    proc(7600, 1049, "MainThread", [NODE, SCRIPT, "hold", "--", "make"], 1_000);
    locks([[800, alpha]], []);
    execMark("token-c", 7600, alpha.id, null);
    const old = (NOW - 5 * MINUTE) / 1000;
    const [mark] = readdirSync(pool).filter((n) => n.includes("exec"));
    utimesSync(join(pool, mark ?? ""), old, old);
    const shape = await snap();
    expect(shape.heldCommands).toEqual([]);
    expect(shape.files.map((f) => [f.flag, f.path])).toEqual([
      ["stale-pool-mark", join(pool, mark ?? "")],
    ]);
  });

  test("--repo keeps the current repository's held commands only", async () => {
    serve(800, alpha, [localExec()]);
    const wrapper = proc(7100, 1049, "MainThread", [NODE, SCRIPT, "exec", "--", "pytest"], 1_000);
    serve(900, beta, [entry({ command: "pytest", wrapper: harness(wrapper), placement: "local" })]);
    locks(
      [
        [800, alpha],
        [900, beta],
      ],
      [],
    );
    const all = await snap();
    expect(all.heldCommands?.map((h) => h.command)).toEqual(["pnpm test", "pytest"]);
    const current = await snap({ ...host.places, commonDir: alpha.commonDir }, true);
    expect(current.heldCommands?.map((h) => h.root)).toEqual([alpha.root]);
    // The totals follow: beta's command is not counted.
    expect(current.squeal.privateBytes).toBe((100_000 + 280_000) * KB);
  });
});
