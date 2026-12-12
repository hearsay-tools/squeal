import { readFileSync } from "node:fs";
import { join } from "node:path";
import { createDarwinSource } from "../../../src/core/ps/darwin.js";
import type { ProcessTable } from "../../../src/core/ps/source.js";
import { DARWIN_LINES, LSTART_CASES } from "./darwin-texts.js";
import { type CpuMs, call, callResult, type Step } from "./steps.js";
import { inZone, recordZone } from "./zone.js";

/*
 * Row 032-18: the macOS cases. `createDarwinSource({ run, os, now })` over
 * recorded `ps`, `vm_stat` and `sysctl` outputs and given `node:os` values,
 * in a named time zone, since `ps` prints each start in local time. These
 * run on every OS: nothing is spawned.
 */

const FIXTURES = join(import.meta.dirname, "..", "..", "ps", "fixtures", "darwin");
/**
 * A fixture output. Another user's home in `ps-1.txt` moves under `/Users/user`, since the
 * private-material check refuses any other home name in new lines; the source reads no path.
 */
const fixture = (name: string): string =>
  readFileSync(join(FIXTURES, name), "utf8").replace(/\/Users\/(?=other\/)/g, "/Users/user/");

export const PS_COMMAND = [
  "env",
  "-u",
  "LC_ALL",
  "LC_TIME=C",
  "ps",
  "-axww",
  "-o",
  "pid=,ppid=,pgid=,uid=,nice=,time=,rss=,lstart=,command=",
].join(" ");
const COMMANDS: Record<string, string> = {
  ps: PS_COMMAND,
  vm_stat: "vm_stat",
  sysctl: "sysctl -n vm.swapusage",
};

export interface DarwinOsInput {
  readonly loadavg: readonly number[];
  readonly totalmem: number;
  readonly cpus: readonly CpuMs[];
  readonly availableParallelism: number;
  readonly uptime: number;
}

export interface DarwinCase {
  readonly name: string;
  readonly zone: string;
  /** The zone's window: the first and last year it is recorded for. */
  readonly years: readonly [number, number];
  /** Local `[year, month (1-12), day, h, m, s]` of the boot and of now (now plus `nowMs`). */
  readonly boot: readonly number[];
  readonly now: readonly number[];
  readonly nowMs?: number;
  /** The `uptime()` value; the boot's distance from now by default. */
  readonly uptime?: number;
  readonly outputs: {
    readonly ps: string | null;
    readonly vm_stat: string | null;
    readonly sysctl: string | null;
  };
  readonly os?: Partial<Omit<DarwinOsInput, "uptime">>;
  readonly steps: readonly Step[];
}

const CPU = { user: 40_000, nice: 0, sys: 10_000, idle: 150_000, irq: 0 };
const STANDARD = {
  ps: fixture("ps-1.txt"),
  vm_stat: fixture("vm_stat.txt"),
  sysctl: fixture("swapusage.txt"),
};
const BOOT = [2026, 10, 13, 8, 0, 0];
const NOW = [2026, 10, 21, 10, 21, 0];
const PIDS = [1, 612, 4810, 5120, 5233, 5240, 5301, 8120, 6001, 7002, 9999];
const set = (command: string, output: string | null): Step => ({ op: "set", command, output });

const reads = (pids: readonly number[]) =>
  pids.flatMap((pid) => [call("cmdline", { pid }), call("memory", { pid })]);
const unread = [
  call("markOf", { pid: 4810 }),
  call("fds", { pid: 4810 }),
  call("locks"),
  call("fileKey", { path: "alpha/.git/squeal/locks/x.sqlite" }),
  call("unixListeners"),
  call("pidNamespace"),
];
const standard = (name: string, zone: string): DarwinCase => ({
  name,
  zone,
  years: [2026, 2026],
  boot: BOOT,
  now: NOW,
  nowMs: 437,
  outputs: STANDARD,
  steps: [
    call("properties"),
    call("clockTicks"),
    call("bootTime"),
    call("processTable"),
    ...reads(PIDS),
    ...unread,
    call("host"),
    set("ps", fixture("ps-2.txt")),
    call("processTable"),
    ...reads([4810, 5233, 5240, 5301]),
  ],
});

export const DARWIN_CASES: readonly DarwinCase[] = [
  standard("ps-utc", "UTC"),
  standard("ps-warsaw", "Europe/Warsaw"),
  {
    name: "malformed-lines",
    zone: "UTC",
    years: [2026, 2026],
    boot: BOOT,
    now: NOW,
    outputs: { ...STANDARD, ps: fixture("ps-malformed.txt") },
    steps: [call("processTable"), ...reads([4810, 812, 813, 814, 815, 816, 5233])],
  },
  {
    name: "ps-fails-and-empty",
    zone: "UTC",
    years: [2026, 2026],
    boot: BOOT,
    now: NOW,
    outputs: { ...STANDARD, ps: null },
    steps: [
      ...reads([4810]),
      call("processTable"),
      call("processTable", { pids: [4810] }),
      set("ps", ""),
      call("processTable"),
      ...reads([4810]),
      set("ps", fixture("ps-1.txt")),
      call("processTable", { pids: [4810] }),
      set("ps", null),
      call("processTable"),
      ...reads([4810]),
    ],
  },
  {
    name: "pids-and-since",
    zone: "UTC",
    years: [2026, 2026],
    boot: BOOT,
    now: NOW,
    outputs: STANDARD,
    steps: [
      call("processTable", { pids: [5233, 9999, 4810, 5233] }),
      call("processTable", { pids: [] }),
      call("processTable", { pids: [612] }),
      set("ps", fixture("ps-2.txt")),
      call("processTable", { pids: [], since: 2 }),
      call("processTable", { pids: [4810], since: 2 }),
      call("processTable", { since: 2 }),
    ],
  },
  {
    name: "host-outputs",
    zone: "UTC",
    years: [2026, 2026],
    boot: BOOT,
    now: NOW,
    outputs: STANDARD,
    steps: [
      call("host"),
      ...DARWIN_LINES.flatMap(([command, output]): Step[] => [set(command, output), call("host")]),
      { op: "cpus", cpus: [] },
      call("host"),
      { op: "cpus", cpus: [CPU, { ...CPU, irq: 125, nice: 7.5 }, { ...CPU, user: 1e308 }] },
      call("host"),
    ],
  },
  ...(
    [
      ["load-short", { loadavg: [] }],
      ["load-not-finite", { loadavg: [1, Number.NaN, 2] }],
      ["load-four", { loadavg: [1, 2, 3, 4], totalmem: 1024 }],
      [
        "load-infinite",
        { loadavg: [1, 2, Number.POSITIVE_INFINITY], totalmem: 0, availableParallelism: 1 },
      ],
    ] as const
  ).map(
    ([name, os]): DarwinCase => ({
      name: `os-${name}`,
      zone: "UTC",
      years: [2026, 2026],
      boot: BOOT,
      now: NOW,
      outputs: STANDARD,
      os,
      steps: [call("host")],
    }),
  ),
  {
    name: "uptime-not-a-number",
    zone: "UTC",
    years: [2026, 2026],
    boot: BOOT,
    now: NOW,
    uptime: Number.NaN,
    outputs: STANDARD,
    steps: [call("bootTime"), call("processTable", { pids: [4810, 7002] })],
  },
  ...LSTART_CASES.map(
    ([name, zone, years, boot, now, ps]): DarwinCase => ({
      name,
      zone,
      years,
      boot,
      now,
      outputs: { ...STANDARD, ps },
      steps: [call("bootTime"), call("processTable"), ...reads([20, 21, 22, 23])],
    }),
  ),
];

/** `new Date(...fields)` in the current zone, `fields[1]` counted from 1. */
const local = (f: readonly number[]): number =>
  new Date(f[0] ?? 0, (f[1] ?? 1) - 1, f[2] ?? 1, f[3] ?? 0, f[4] ?? 0, f[5] ?? 0).getTime();

/** One case's golden line, run with `TZ` set to its zone. */
export function darwinLine(c: DarwinCase): object {
  return inZone(c.zone, () => {
    const zone = recordZone(c.zone, c.years[0], c.years[1]);
    const now = local(c.now) + (c.nowMs ?? 0);
    const os: DarwinOsInput = {
      loadavg: [3.25, 2.5, 1.75],
      totalmem: 16 * 1024 ** 3,
      cpus: [CPU, CPU],
      availableParallelism: 8,
      ...c.os,
      uptime: c.uptime ?? Math.floor(now / 1000) - local(c.boot) / 1000,
    };
    let cpus = os.cpus;
    const outputs: Record<string, string | null> = {
      [PS_COMMAND]: c.outputs.ps,
      vm_stat: c.outputs.vm_stat,
      "sysctl -n vm.swapusage": c.outputs.sysctl,
    };
    const commands: string[] = [];
    const source = createDarwinSource({
      now: () => now,
      run: (command, args) => {
        const line = [command, ...args].join(" ");
        commands.push(line);
        if (!(line in outputs)) throw new Error(`unexpected command: ${line}`);
        return outputs[line] ?? null;
      },
      os: {
        loadavg: () => os.loadavg,
        totalmem: () => os.totalmem,
        cpus: () => cpus.map((times) => ({ times: { ...times } })),
        availableParallelism: () => os.availableParallelism,
        uptime: () => os.uptime,
      },
    });
    const tables: (ProcessTable | undefined)[] = [];
    const results: unknown[] = [];
    for (const step of c.steps) {
      if (step.op === "call") {
        const { result, table } = callResult(
          source,
          step,
          tables,
          (path) => path,
          (uid) => uid,
        );
        results.push(result);
        tables.push(table);
      } else if (step.op === "set") {
        const command = COMMANDS[step.command];
        if (command === undefined) throw new Error(`no command ${step.command}`);
        outputs[command] = step.output;
      } else if (step.op === "cpus") cpus = step.cpus;
      else throw new Error(`a macOS case has no ${step.op} step`);
    }
    return {
      kind: "darwin",
      name: c.name,
      input: { zone, now, os, outputs: c.outputs, steps: c.steps },
      output: { results, commands },
    };
  });
}
