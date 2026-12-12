import { mkdirSync, mkdtempSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createProcSource } from "../../../src/core/ps/proc.js";
import type { ProcessTable } from "../../../src/core/ps/source.js";
import {
  type FixtureProcess,
  LOCKS,
  PROCESSES,
  SS_XLE,
  statLine,
  writeHost,
  writeProcess,
  writeTree,
} from "../../ps/fixture.js";
import {
  CMDLINES,
  ENVIRONS,
  FD_CASES,
  HOST_FILES,
  LOCK_LINES,
  SS_OUTPUTS,
  STAT_LINES,
  STATUS_FILES,
} from "./proc-texts.js";
import { call, callResult, everything, type Step } from "./steps.js";
import { type Entry, readTree, removeTree, writeEntries } from "./tree.js";

/*
 * Row 032-18: the `/proc` cases. Each builds a tree with `test/ps/fixture.ts`
 * (or raw files where the fixture cannot write the case), records it with
 * `readTree`, and runs its steps through `createProcSource({ root, run })`
 * with a recorded `ss -xle` output.
 */

export interface ProcCase {
  readonly name: string;
  readonly build: (root: string) => void;
  /** What `ss -xle` prints at first; `null` fails it. */
  readonly ss: string | null;
  readonly cpus: number;
  readonly steps: readonly Step[];
}

const FIXTURE_PIDS = [...PROCESSES.map((p) => p.pid), 4242, 99999];
const fixture = (pid: number): FixtureProcess => {
  const p = PROCESSES.find((q) => q.pid === pid);
  if (p === undefined) throw new Error(`no fixture process ${pid}`);
  return p;
};

/** The entries `writeProcess(p)` makes, under `proc/`. */
function processEntries(p: FixtureProcess): Entry[] {
  const scratch = mkdtempSync(join(tmpdir(), "squeal-ps-source-add-"));
  try {
    mkdirSync(join(scratch, "proc"));
    writeProcess(scratch, p);
    return readTree(scratch).filter((e) => e.path !== "proc");
  } finally {
    removeTree(scratch);
  }
}

/** `proc/<name>/<file>` with `bytes`, its directory made. */
function put(root: string, path: string, bytes: string | Buffer): void {
  const full = join(root, "proc", path);
  mkdirSync(join(full, ".."), { recursive: true });
  writeFileSync(full, bytes);
}

/** A process directory with a stat line of the fixture's shape and `files`. */
function raw(root: string, dir: string, comm: string, files: Record<string, string | Buffer>) {
  const p = { ...fixture(349493), pid: Number(dir) || 1, comm };
  put(root, `${dir}/stat`, statLine(p).replace(/^\d+/, dir));
  for (const [name, bytes] of Object.entries(files)) put(root, `${dir}/${name}`, bytes);
}

const perProcess = (pids: readonly number[]) =>
  pids.flatMap((pid) =>
    (["cmdline", "markOf", "memory", "fds"] as const).map((m) => call(m, { pid })),
  );

export const PROC_CASES: readonly ProcCase[] = [
  {
    name: "fixture-tree",
    build: writeTree,
    ss: SS_XLE,
    cpus: 24,
    steps: [...everything(FIXTURE_PIDS), call("fileKey", { path: "missing.lock" })],
  },
  {
    name: "table-pids-and-since",
    build: writeTree,
    ss: null,
    cpus: 24,
    steps: [
      call("processTable", { pids: [2353452, 4242, 99999] }),
      call("processTable", { pids: [] }),
      call("processTable", { pids: [2353452, 1049, 2353452, 777] }),
      call("processTable"),
      { op: "add", entries: processEntries({ ...fixture(2353452), pid: 6001 }) },
      { op: "add", entries: processEntries({ ...fixture(349493), pid: 6000, childTicks: 1_234 }) },
      call("processTable", { pids: [2353452], since: 3 }),
      call("processTable", { pids: [], since: 3 }),
      call("processTable", { since: 3 }),
      call("processTable", { pids: [6000] }),
    ],
  },
  {
    name: "vanished-process",
    build: writeTree,
    ss: SS_XLE,
    cpus: 24,
    steps: [
      call("processTable"),
      { op: "remove", path: "proc/2353452" },
      ...perProcess([2353452]),
      call("processTable", { pids: [2353452] }),
      call("processTable"),
    ],
  },
  {
    name: "stat-lines",
    build: (root) => {
      for (const [dir, text] of STAT_LINES) put(root, `${dir}/stat`, text);
    },
    ss: null,
    cpus: 4,
    steps: [
      call("processTable"),
      call("processTable", { pids: [42, 43, 1e30, 5000, 5003, 1.5, -0, Number.NaN] }),
    ],
  },
  {
    name: "cmdline-bytes",
    build: (root) => {
      for (const [dir, bytes] of CMDLINES) raw(root, dir, "args", { cmdline: bytes });
      raw(root, "7099", "none", {});
    },
    ss: null,
    cpus: 4,
    steps: [
      ...CMDLINES.map(([dir]) => call("cmdline", { pid: Number(dir) })),
      call("cmdline", { pid: 7099 }),
    ],
  },
  {
    name: "environ-marks",
    build: (root) => {
      for (const [dir, bytes] of ENVIRONS) raw(root, dir, "env", { environ: bytes });
      writeProcess(root, { ...fixture(1200), pid: 8090 });
      raw(root, "8091", "noenv", {});
    },
    ss: null,
    cpus: 4,
    steps: [
      ...ENVIRONS.map(([dir]) => call("markOf", { pid: Number(dir) })),
      call("markOf", { pid: 8090 }),
      call("markOf", { pid: 8091 }),
    ],
  },
  {
    name: "fds",
    build: (root) => {
      for (const c of FD_CASES) {
        raw(root, c.dir, "fds", {});
        mkdirSync(join(root, "proc", c.dir, "fd"), { recursive: true });
        for (const [fd, target] of c.links)
          symlinkSync(target, join(root, "proc", c.dir, "fd", fd));
        for (const fd of c.files) writeFileSync(join(root, "proc", c.dir, "fd", fd), "");
      }
      writeProcess(root, { ...fixture(349493), pid: 9050 });
      // `fixture.ts` gives another user's fd directory no way in: mode 000.
      put(root, "9051/stat", statLine({ ...fixture(349493), pid: 9051 }));
      mkdirSync(join(root, "proc", "9051", "fd"), { mode: 0o000 });
      raw(root, "9052", "nofd", {});
    },
    ss: null,
    cpus: 4,
    steps: [
      ...FD_CASES.map((c) => call("fds", { pid: Number(c.dir) })),
      ...[9050, 9051, 9052].map((pid) => call("fds", { pid })),
    ],
  },
  {
    name: "status-memory",
    build: (root) => {
      for (const [dir, text] of STATUS_FILES) raw(root, dir, "mem", { status: text });
    },
    ss: null,
    cpus: 4,
    steps: STATUS_FILES.map(([dir]) => call("memory", { pid: Number(dir) })),
  },
  {
    name: "locks-lines",
    build: (root) => {
      writeHost(root);
      put(root, "locks", `${LOCKS}\n${LOCK_LINES.join("\n")}\n`);
    },
    ss: null,
    cpus: 4,
    steps: [call("locks"), { op: "remove", path: "proc/locks" }, call("locks")],
  },
  {
    name: "ss-outputs",
    build: writeHost,
    ss: SS_XLE,
    cpus: 4,
    steps: [
      call("unixListeners"),
      ...SS_OUTPUTS.flatMap((output): Step[] => [
        { op: "set", command: "ss", output },
        call("unixListeners"),
      ]),
    ],
  },
  {
    name: "host-files",
    build: writeHost,
    ss: null,
    cpus: 8,
    steps: [
      call("host"),
      call("bootTime"),
      { op: "remove", path: "proc/pressure" },
      call("host"),
      ...HOST_FILES.flatMap((files): Step[] => [
        {
          op: "add",
          entries: files.map(
            ([path, text]): Entry =>
              text === null
                ? { path: `proc/${path}`, type: "dir" }
                : { path: `proc/${path}`, type: "file", text },
          ),
        },
        call("host"),
        call("bootTime"),
      ]),
    ],
  },
  {
    name: "no-proc",
    build: () => {},
    ss: null,
    cpus: 2,
    steps: [...everything([1, 4242]), call("fileKey", { path: "proc" })],
  },
];

/** One case's golden line: its tree, `ss`, CPUs and steps, and what the source gave. */
export function procLine(c: ProcCase): object {
  const root = mkdtempSync(join(tmpdir(), "squeal-ps-source-"));
  try {
    c.build(root);
    const tree = readTree(root);
    let ss = c.ss;
    const commands: string[] = [];
    const source = createProcSource({
      root,
      availableParallelism: () => c.cpus,
      run: (command, args) => {
        commands.push([command, ...args].join(" "));
        return command === "ss" ? ss : null;
      },
    });
    const tables: (ProcessTable | undefined)[] = [];
    const results: unknown[] = [];
    const self = process.getuid?.() ?? null;
    for (const step of c.steps) {
      if (step.op === "call") {
        const { result, table } = callResult(
          source,
          step,
          tables,
          (path) => join(root, path),
          (uid) => (uid !== null && uid === self ? "self" : uid),
        );
        results.push(result);
        tables.push(table);
      } else if (step.op === "set") ss = step.output;
      else if (step.op === "remove") removeTree(join(root, step.path));
      else if (step.op === "add") writeEntries(root, step.entries);
      else throw new Error(`a /proc case has no ${step.op} step`);
    }
    return {
      kind: "proc",
      name: c.name,
      input: { tree, ss: c.ss, cpus: c.cpus, steps: c.steps },
      output: { results, commands },
    };
  } finally {
    removeTree(root);
  }
}
