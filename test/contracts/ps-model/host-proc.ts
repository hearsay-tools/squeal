import fs, { readlinkSync as boundReadlink } from "node:fs";
import { syncBuiltinESMExports } from "node:module";

/*
 * Review wave-3b B5: the golden reads fixture trees only, never the host's
 * `/proc`. While `withoutHostProc` runs, `node:fs`'s path readers (and the
 * ES module bindings `src/` imports them through) record every path under
 * `/proc` they are given; any such read fails generation, even one the code
 * under test swallows. One read is served instead: `/proc/self/ns/pid`,
 * which `pidNamespace()` (`src/core/delivery/harness-process.ts`) reads for
 * `leaseProcessAlive`, gives `withPidNamespace`'s namespace while one is set
 * (a generator-side seam; `src/` is unchanged).
 */

const GUARDED = [
  "accessSync",
  "existsSync",
  "lstatSync",
  "openSync",
  "opendirSync",
  "readdirSync",
  "readFileSync",
  "readlinkSync",
  "realpathSync",
  "statSync",
] as const;

const NAMESPACE_LINK = "/proc/self/ns/pid";

let served: string | null = null;

const isHostProc = (path: unknown): string | null => {
  const text =
    typeof path === "string"
      ? path
      : path instanceof URL
        ? path.pathname
        : Buffer.isBuffer(path)
          ? path.toString()
          : null;
  return text !== null && (text === "/proc" || text.startsWith("/proc/")) ? text : null;
};

/** Runs `run` with `/proc/self/ns/pid` read as `namespace`. */
export function withPidNamespace<T>(namespace: string, run: () => T): T {
  const saved = served;
  served = namespace;
  try {
    return run();
  } finally {
    served = saved;
  }
}

/** Runs `run`, failing when anything it ran read a path under the host's `/proc`. */
export async function withoutHostProc<T>(run: () => Promise<T>): Promise<T> {
  const reads: string[] = [];
  const mutable = fs as unknown as Record<string, unknown>;
  const real = Object.fromEntries(GUARDED.map((name) => [name, mutable[name]])) as Record<
    string,
    (...args: unknown[]) => unknown
  >;
  for (const name of GUARDED) {
    const original = real[name] as (...args: unknown[]) => unknown;
    const guarded = (path: unknown, ...rest: unknown[]): unknown => {
      const proc = isHostProc(path);
      if (proc !== null) {
        if (name === "readlinkSync" && proc === NAMESPACE_LINK && served !== null) return served;
        reads.push(`${name}(${proc})`);
      }
      return original.call(fs, path, ...rest);
    };
    if ("native" in original) Object.assign(guarded, { native: original.native });
    mutable[name] = guarded;
  }
  syncBuiltinESMExports();
  try {
    // The bindings `src/` imports must be the guarded ones, or the guard sees nothing.
    if (boundReadlink !== mutable.readlinkSync)
      throw new Error("the /proc guard did not reach node:fs's module bindings");
    const result = await run();
    if (reads.length > 0)
      throw new Error(`the golden read the host's /proc: ${[...new Set(reads)].join(", ")}`);
    return result;
  } finally {
    for (const name of GUARDED) mutable[name] = real[name];
    syncBuiltinESMExports();
  }
}
