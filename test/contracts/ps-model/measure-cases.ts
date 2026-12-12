import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { cpuShare, hostTotals, memoryShare } from "../../../src/core/ps/host.js";
import { below, measure, sumCosts } from "../../../src/core/ps/measure.js";
import type { Sample } from "../../../src/core/ps/model.js";
import { createProcSource } from "../../../src/core/ps/proc.js";
import type { ProcessTable, PsSource } from "../../../src/core/ps/source.js";
import { type FixtureProcess, writeHost, writeProcess } from "../../ps/fixture.js";
import { stringify } from "./host.js";
import { readTree } from "./tree.js";

/*
 * Row 032-20: two samples of a fixture `/proc` tree with CPU moving between
 * them (spec 014 D4). The first tree is read, replaced by the second, and
 * read again the way `readWindow` reads it: the processes below the rows,
 * and what was born since. The samples' times are the case's; Rust's
 * `take_sample` takes them from an injected clock. `childTicks: false`
 * reads the tables with no children's times, as macOS gives (D10).
 */

export interface MeasureCase {
  readonly name: string;
  readonly pids: readonly number[];
  readonly first: {
    readonly atMs: number;
    readonly processes: readonly FixtureProcess[];
    readonly cpu: string;
    /** `/proc/meminfo` in place of the fixture's. */
    readonly meminfo?: string;
  };
  readonly second: {
    readonly atMs: number;
    readonly processes: readonly FixtureProcess[];
    readonly cpu: string;
    readonly meminfo?: string;
  };
  readonly childTicks?: false;
}

const AGE = 1_000;
const MEMORY = { anon: 120_000, shmem: 4_000, swap: 16 };
/** A process `ageS` old that used `ticks` clock ticks (the fixture's rounding gives them back). */
const p = (
  pid: number,
  ppid: number,
  ticks: number,
  more: Partial<FixtureProcess> = {},
): FixtureProcess => ({
  pid,
  ppid,
  pgid: ppid,
  comm: "node",
  nice: 0,
  ageS: AGE,
  lifeCpuPct: ticks / (AGE / 100) / 100,
  cmdline: ["node", `w${pid}`],
  memoryKb: MEMORY,
  ...more,
});
/** `process` with no memory: a zombie, or one whose `status` holds none. */
const noMemory = (process: FixtureProcess): FixtureProcess => {
  const { memoryKb: _, ...rest } = process;
  return rest;
};
const cpu = (busy: number, idle: number): string => `cpu  ${busy} 0 0 ${idle} 0 0 0 0 0 0`;

export const MEASURE_CASES: readonly MeasureCase[] = [
  {
    // 100 lives through; 101 grows; 102 ends and 100 waited for it; 103 is born under 101;
    // 104's pid is taken by another process; 105 turns zombie; 200 is a row born in the window;
    // 300 is a row that ended, waited for by 100; 400 is no row's.
    name: "cpu-moves-between-samples",
    pids: [100, 300, 200, 999],
    first: {
      atMs: 1_000,
      cpu: cpu(1_000_000, 4_000_000),
      processes: [
        p(1, 0, 10, { comm: "systemd" }),
        p(100, 1, 5_000, { childTicks: 100 }),
        p(101, 100, 2_000),
        p(102, 100, 300, { childTicks: 40 }),
        p(104, 100, 700),
        p(105, 100, 50),
        p(300, 100, 900),
        p(400, 1, 80),
      ],
    },
    second: {
      atMs: 3_000,
      cpu: cpu(1_000_400, 4_000_300),
      processes: [
        p(1, 0, 10, { comm: "systemd" }),
        p(100, 1, 5_120, { childTicks: 100 + 340 + 700 + 900 + 25 }),
        p(101, 100, 2_600),
        p(103, 101, 150, { ageS: 1, childTicks: 20 }),
        p(104, 100, 30, { ageS: 2 }),
        noMemory(p(105, 100, 70, { state: "Z" })),
        p(200, 1, 400, { ageS: 1 }),
        p(201, 200, 60, { ageS: 1 }),
        // Born in the window as each other's parent: a table read across a reused pid.
        p(500, 501, 10, { ageS: 1 }),
        p(501, 500, 10, { ageS: 1 }),
        p(400, 1, 95),
      ],
    },
  },
  {
    // 10's parent 1 ends with it: nobody is seen waiting, so 10 and 11 are lower bounds;
    // 20 reaped too little to have waited for its child; 30 is a zombie that held one.
    name: "reapers-unknown",
    pids: [10, 20, 30, 40],
    first: {
      atMs: 0,
      cpu: cpu(500, 500),
      processes: [
        p(5, 0, 1, { childTicks: 0 }),
        p(9, 5, 100, { childTicks: 0 }),
        p(10, 9, 200),
        p(11, 10, 50),
        p(20, 5, 300, { childTicks: 10 }),
        p(21, 20, 400),
        p(30, 5, 100, { childTicks: 0 }),
        p(31, 30, 60),
        p(40, 5, 100),
      ],
    },
    second: {
      atMs: 500,
      cpu: cpu(500, 600),
      processes: [
        p(5, 0, 1, { childTicks: 0 }),
        p(20, 5, 320, { childTicks: 110 }),
        noMemory(p(30, 5, 100, { state: "Z", childTicks: 60 })),
        // Its ticks fell: a table read across a reused counter gives no window CPU.
        p(40, 5, 90),
      ],
    },
  },
  {
    name: "children-unread",
    pids: [100, 300],
    childTicks: false,
    first: {
      atMs: 10,
      cpu: cpu(100, 100),
      processes: [p(100, 1, 1_000), p(101, 100, 200), p(102, 100, 100), p(300, 1, 10)],
    },
    second: {
      atMs: 1_010,
      cpu: cpu(150, 200),
      // 103 is born in the window, with no children's times to add.
      processes: [
        p(100, 1, 1_100),
        p(101, 100, 260),
        p(103, 100, 30, { ageS: 1 }),
        noMemory(p(300, 1, 10)),
      ],
    },
  },
  {
    // No CPU line and no MemTotal: the host's shares are unknown. Row 20 lives; its child 21
    // and row 22 below it end: nobody is left to have waited for 22. 70 is born under 69,
    // which no sample holds.
    name: "host-unread-and-orphans",
    pids: [20, 22, 60],
    first: {
      atMs: 0,
      cpu: "",
      meminfo: "MemAvailable:   16890700 kB\n",
      processes: [
        p(1, 0, 10),
        p(20, 1, 300),
        p(21, 20, 400, { childTicks: 10 }),
        p(22, 21, 50),
        p(60, 1, 100),
      ],
    },
    second: {
      atMs: 1_000,
      cpu: "",
      meminfo: "MemAvailable:   16890700 kB\n",
      processes: [p(1, 0, 10), p(20, 1, 320), p(60, 1, 120), p(70, 69, 5, { ageS: 1 })],
    },
  },
  {
    // The samples at one moment: no window, so no window CPU.
    name: "no-window",
    pids: [100],
    // All memory available: no memory is used, so no memory share.
    first: { atMs: 7, cpu: cpu(100, 100), processes: [p(100, 1, 1_000)] },
    second: {
      atMs: 7,
      cpu: cpu(200, 100),
      meminfo: "MemTotal:       16890700 kB\nMemAvailable:   16890700 kB\n",
      processes: [p(100, 1, 1_100)],
    },
  },
];

function withoutChildTicks(source: PsSource): PsSource {
  const unread = (table: ProcessTable): ProcessTable =>
    new Map([...table].map(([pid, row]) => [pid, { ...row, childTicks: null }]));
  return {
    platform: source.platform,
    memoryKind: source.memoryKind,
    readsMarks: source.readsMarks,
    clockTicks: () => source.clockTicks(),
    bootTime: () => source.bootTime(),
    processTable: (pids, since) => unread(source.processTable(pids, since)),
    cmdline: (pid) => source.cmdline(pid),
    markOf: (pid) => source.markOf(pid),
    memory: (pid) => source.memory(pid),
    fds: (pid) => source.fds(pid),
    locks: () => source.locks(),
    fileKey: (path) => source.fileKey(path),
    unixListeners: () => source.unixListeners(),
    pidNamespace: () => source.pidNamespace(),
    host: () => source.host(),
  };
}

function writeSample(base: string, s: MeasureCase["first"]): ReturnType<typeof readTree> {
  rmSync(join(base, "proc"), { recursive: true, force: true });
  writeHost(base);
  writeFileSync(join(base, "proc", "stat"), `${s.cpu}\nbtime 1792000000\n`);
  if (s.meminfo !== undefined) writeFileSync(join(base, "proc", "meminfo"), s.meminfo);
  for (const process of s.processes) writeProcess(base, process);
  return readTree(base);
}

export function measureLine(c: MeasureCase): object {
  const base = mkdtempSync(join(tmpdir(), "squeal-ps-model-"));
  try {
    const proc = createProcSource({ root: base, run: () => null, availableParallelism: () => 4 });
    const source = c.childTicks === false ? withoutChildTicks(proc) : proc;
    const firstTree = writeSample(base, c.first);
    const firstHost = source.host();
    const first: Sample = { atMs: c.first.atMs, table: source.processTable(), host: firstHost };
    const secondTree = writeSample(base, c.second);
    const tree = below(first.table, c.pids);
    const secondHost = source.host();
    const second: Sample = {
      atMs: c.second.atMs,
      table: source.processTable(
        [...new Set([...c.pids, ...tree])],
        tree.length > 0 ? first.table : undefined,
      ),
      host: secondHost,
    };
    const costs = measure(source, first, second, c.pids);
    const sum = sumCosts([...costs.values()]);
    const host = hostTotals(firstHost, secondHost);
    const output = {
      below: tree,
      second: [...second.table.keys()],
      costs,
      sum,
      host,
      cpuShare: cpuShare(sum.cpuPct, first, second, source.clockTicks()),
      memoryShare: memoryShare(sum.privateBytes, host),
    };
    const input = {
      pids: c.pids,
      childTicks: c.childTicks !== false,
      first: { atMs: c.first.atMs, tree: firstTree },
      second: { atMs: c.second.atMs, tree: secondTree },
    };
    return JSON.parse(stringify({ kind: "measure", name: c.name, input, output })) as object;
  } finally {
    rmSync(base, { recursive: true, force: true });
  }
}

export const measureLines = (): object[] => MEASURE_CASES.map(measureLine);
