import { extname } from "node:path";
import type { DevEnvironment } from "vite";
import type { AbsolutePath } from "../../core/types/common.js";
import type { OwnWrite, RecordedFile } from "../observe/read.js";
import type { ImportReads } from "./runtime-imports.js";

/** One answer of Vite to a worker that asked for a module of a project file. */
export interface Served {
  /** When the worker's question came, `process.hrtime.bigint()`. */
  readonly at: bigint;
  /** The sha1 of the source that Vite transformed. Undefined: nobody knows. */
  readonly source: string | undefined;
  /** It imports nothing but what Node has built in. */
  readonly alone: boolean;
}

/** Of these only the text decides what Vite makes of it, and no `tsconfig.json` above it. */
const PLAIN = new Set([".js", ".mjs", ".json"]);

/** Does what Vite made of the module `id` import no other file? */
export function importsNothing(environment: DevEnvironment, id: string): boolean {
  const node = environment.moduleGraph.getModuleById(id);
  const made = node?.transformResult;
  if (!node || !made || node.importedModules.size > 0) return false;
  return [...(made.deps ?? []), ...(made.dynamicDeps ?? [])].every((dep) =>
    dep.startsWith("node:"),
  );
}

/**
 * Row 032-1196: the modules of `imported` that `file` itself wrote, whole and before anything
 * asked for them, so what stood there before, or what a person makes of them later, says nothing
 * to the test. Vite reads a module for the worker, so the recorder sees no read:
 *
 * - each time that Vite was asked for it, the last thing that the test had done to the file was to
 *   write it, and what Vite transformed has the bytes of that write;
 * - nobody else in this run wrote, read or loaded it. Two projects can have the same test file,
 *   and then nobody knows whose write it was.
 */
export function ownModules(
  file: AbsolutePath,
  run: {
    /** Before the imports are added to it. */
    readonly recorded: ReadonlyMap<AbsolutePath, RecordedFile>;
    readonly imported: ReadonlyMap<AbsolutePath, ImportReads>;
    readonly served: ReadonlyMap<AbsolutePath, readonly Served[]>;
    /** Of this run, one for each project. */
    readonly files: readonly AbsolutePath[];
  },
): Set<AbsolutePath> {
  const own = new Set<AbsolutePath>();
  const entry = run.recorded.get(file);
  const reads = run.imported.get(file);
  if (entry?.wrote === undefined || reads === undefined) return own;
  if (run.files.filter((other) => other === file).length !== 1) return own;
  for (const path of reads.modules) {
    const wrote = entry.wrote.get(path);
    if (wrote === undefined || !PLAIN.has(extname(path)) || reads.missed.has(path)) continue;
    if (reads.other.has(path) || entry.missed.has(path) || entry.modules.has(path)) continue;
    if (entry.paths.has(path) && !entry.verified?.has(path)) continue;
    const answers = run.served.get(path) ?? [];
    if (answers.length === 0 || !answers.every((answer) => isOf(answer, wrote))) continue;
    if (others(file, run.recorded).some((other) => touches(other, path))) continue;
    if (others(file, run.imported).some((o) => o.paths.has(path) || o.missed.has(path))) continue;
    own.add(path);
  }
  return own;
}

function isOf({ at, source, alone }: Served, wrote: readonly OwnWrite[]): boolean {
  const before = wrote.filter((write) => write.at < at);
  return alone && source !== undefined && before.at(-1)?.hash === source;
}

function others<T>(file: AbsolutePath, all: ReadonlyMap<AbsolutePath, T>): T[] {
  return [...all].filter(([name]) => name !== file).map(([, entry]) => entry);
}

function touches(entry: RecordedFile, path: AbsolutePath): boolean {
  return [entry.paths, entry.written, entry.modules, entry.missed].some((set) => set.has(path));
}
