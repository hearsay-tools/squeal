import type { ProcessTable, PsSource } from "../../../src/core/ps/source.js";
import type { Entry } from "./tree.js";

/*
 * Row 032-18: the steps of one golden case, as data both sides interpret.
 * A `call` asks the source one method and adds its result to `results`; the
 * other steps change what the source reads next (a file, a command's output).
 */

export type Method =
  | "properties"
  | "clockTicks"
  | "bootTime"
  | "processTable"
  | "cmdline"
  | "markOf"
  | "memory"
  | "fds"
  | "locks"
  | "fileKey"
  | "unixListeners"
  | "pidNamespace"
  | "host";

export interface Call {
  readonly op: "call";
  readonly method: Method;
  /** `processTable`'s `pids`; absent for every process. */
  readonly pids?: readonly number[];
  /** `processTable`'s `since`: the index in `results` of an earlier table. */
  readonly since?: number;
  /** The pid of `cmdline`, `markOf`, `memory` and `fds`. */
  readonly pid?: number;
  /** `fileKey`'s path, relative to the case's root. */
  readonly path?: string;
}

export type Step =
  | Call
  /** What the runner returns from now on, by command: `ss`, `ps`, `vm_stat`, `sysctl`. */
  | { readonly op: "set"; readonly command: string; readonly output: string | null }
  /** The `node:os` CPU times from now on (macOS). */
  | { readonly op: "cpus"; readonly cpus: readonly CpuMs[] }
  | { readonly op: "remove"; readonly path: string }
  | { readonly op: "add"; readonly entries: readonly Entry[] };

export interface CpuMs {
  readonly user: number;
  readonly nice: number;
  readonly sys: number;
  readonly idle: number;
  readonly irq: number;
}

export const call = (method: Method, args: Omit<Call, "op" | "method"> = {}): Call => ({
  op: "call",
  method,
  ...args,
});

/** Every per-process read of `pids`, then every host read. */
export function everything(pids: readonly number[]): Call[] {
  return [
    call("properties"),
    call("clockTicks"),
    call("bootTime"),
    call("processTable"),
    ...pids.flatMap((pid) =>
      (["cmdline", "markOf", "memory", "fds"] as const).map((m) => call(m, { pid })),
    ),
    call("locks"),
    call("unixListeners"),
    call("pidNamespace"),
    call("host"),
  ];
}

/** One call's result as the golden records it; a row's uid passes through `uid`. */
export function callResult(
  source: PsSource,
  step: Call,
  tables: readonly (ProcessTable | undefined)[],
  fileKeyPath: (path: string) => string,
  uid: (uid: number | null) => unknown,
): { result: unknown; table?: ProcessTable } {
  switch (step.method) {
    case "properties":
      return {
        result: {
          platform: source.platform,
          memoryKind: source.memoryKind,
          readsMarks: source.readsMarks,
        },
      };
    case "clockTicks":
      return { result: source.clockTicks() };
    case "bootTime":
      return { result: source.bootTime() };
    case "processTable": {
      const since = step.since === undefined ? undefined : tables[step.since];
      if (step.since !== undefined && since === undefined)
        throw new Error(`step since ${step.since} is not a table`);
      let table: ProcessTable;
      try {
        table = source.processTable(step.pids, since);
      } catch (error) {
        return { result: { error: (error as Error).message } };
      }
      const rows = [...table.values()].map((row) => ({ ...row, uid: uid(row.uid) }));
      return { result: rows, table };
    }
    case "cmdline":
      return { result: source.cmdline(pidOf(step)) };
    case "markOf":
      return { result: source.markOf(pidOf(step)) };
    case "memory":
      return { result: source.memory(pidOf(step)) };
    case "fds":
      return { result: source.fds(pidOf(step)) };
    case "locks":
      return { result: source.locks() };
    case "fileKey":
      return { result: source.fileKey(fileKeyPath(step.path ?? "")) };
    case "unixListeners":
      return { result: source.unixListeners() };
    case "pidNamespace":
      return { result: source.pidNamespace() };
    case "host":
      return { result: source.host() };
  }
}

function pidOf(step: Call): number {
  if (step.pid === undefined) throw new Error(`${step.method} needs a pid`);
  return step.pid;
}
