import { createHash } from "node:crypto";
import { extname } from "node:path";
import type { EnvironmentModuleNode } from "vite";
import type { Vitest } from "vitest/node";
import { mapConcurrent } from "../../core/fs/concurrency.js";
import type { WorktreePaths } from "../../core/fs/worktree-paths.js";
import { isRacy, sameStat } from "../../core/hash/stat-cache.js";
import type { AbsolutePath, EpochMs } from "../../core/types/common.js";
import type { FileStat } from "../../core/types/watcher.js";
import { hearHooks } from "./disk-moment.js";
import { cachedTransform } from "./stale.js";
import { changedBefore, missingSince, readStamp, statOrNull } from "./stamp.js";

/** What was on disk when Vite read one project file: the stat taken before the read, and the bytes' hash. */
interface Stamp {
  /** The project file the module ID names, its query and any `\0` aside. */
  readonly file: AbsolutePath;
  readonly stat: FileStat;
  readonly hash: string;
  /**
   * 032-1196: the sha1 of the source that Vite transformed, of a file that changed since the run
   * began. `hash` is of a read of its own, which can be another one. `?`: of two sources, or
   * not decided by its text alone.
   */
  source?: string;
  /** When the bytes were hashed: a stat this close to it may hide a same-size rewrite. */
  readonly hashedAt: EpochMs;
  /** When Vite read the file; a later check keeps it. */
  readonly loadedAt: EpochMs;
}

/** A declared input of a virtual module that was missing when the module loaded (row 032-772). */
interface Missing {
  readonly file: AbsolutePath;
  readonly stat: null;
  readonly loadedAt: EpochMs;
}

/** A read `hold` kept for a run's check after it ends (task 001-264). */
interface Held {
  readonly stamps: Map<string, Stamp | Missing>;
  readonly key: string;
  readonly file: AbsolutePath;
  /** What was read, if stamped by `hold`'s time. */
  readonly stamp: Stamp | Missing | undefined;
  readonly loadedAt: EpochMs;
  /** A virtual module's load: a declared input is stamped after it, as in `stale`. */
  readonly after?: EpochMs;
}

/** The bytes on disk and when they were hashed. */
interface Hashed {
  readonly stat: FileStat;
  readonly hash: string;
  readonly hashedAt: EpochMs;
}

/**
 * A plugin container's `load`, whatever arguments its Vite version passes:
 * Vite 8.4.0 overloads it with a second, `{ withMetadata: true }`.
 */
export type Load = (id: string, ...rest: unknown[]) => Promise<unknown>;

/** One plugin container's reads. */
interface Reads {
  /**
   * Per module ID of a project file. Review wave-13c B1: query variants of
   * one file (`mod.ts?variant`, `mod.ts?raw`) are cached as modules of their
   * own, each from its own read, so each keeps its own stamp.
   */
  readonly stamps: Map<string, Stamp>;
  /**
   * Per virtual module ID (one that names no project file): when its load
   * began, and a stamp of each project file its plugin read and declared
   * (`addWatchFile`, a module node without a transform among its imports).
   */
  readonly virtual: Map<
    string,
    { readonly loadedAt: EpochMs; readonly inputs: Map<string, Stamp | Missing> }
  >;
}

/**
 * Task 001-146: a cached transform holds the bytes on disk when Vite read
 * them, while a check key names the bytes the watcher hashed. A revert and
 * its restore inside one watcher batch leave the hash as it was, so no
 * revision names the file and nothing invalidates a transform read in
 * between: every later run executed the reverted bytes under a key naming
 * the restored ones.
 *
 * One per Vitest instance. `attach` stamps each module of a project file a
 * Vite server of the instance loads; `stale` names the project files with a
 * cached module whose bytes on disk are no longer the ones read, comparing
 * stats as the stat cache does (D3) and hashing only when the stat moved or
 * is racy. A cached module of a project file with no stamp was not loaded
 * through a stamped container (cached before `attach`, or by Vitest's
 * `fsModuleCache`): what it holds is not known, so it is stale. A virtual
 * module's declared inputs are stamped at the first check after its load,
 * if they changed before it began; one changed since is stale. One that
 * was missing before the load and still is has not moved (row 032-772), if the
 * run's report names it (`virtualReads`): else no key would follow it.
 */
export class SourceStamps {
  /**
   * Review wave-13b B2: per plugin container, what it read. Two servers (two
   * projects with config files of their own) cache the same file each from
   * its own read, so one stamp per path let the second read hide the first:
   * each transform is checked against its own container's stamp.
   */
  readonly #containers = new WeakMap<object, Reads>();
  /**
   * Task 001-150: what `stale` found moved since the last run's check, and
   * when Vite had read it. The runner part checks during a run, and the
   * caller invalidates what it finds, so the run's own check after it ends
   * no longer sees those transforms; it reads them here.
   */
  #moved: { readonly file: AbsolutePath; readonly loadedAt: EpochMs }[] = [];
  /**
   * Task 001-264: each read of a module cached when the runner part was about
   * to drop transforms during a run. A transform dropped while the bytes it
   * read are still on disk logs nothing in `#moved`, and the run's own check
   * no longer finds it cached; it compares these with the disk instead.
   */
  #held: Held[] = [];
  /**
   * Task 001-343: each read a later load of its module replaced with other
   * bytes, or found gone. A transform in flight when the runner part dropped
   * its module is never cached, so the next load reads the file again; the
   * run's check compares the replaced read too.
   */
  #replaced: {
    readonly stamps: Map<string, Stamp>;
    readonly key: string;
    readonly stamp: Stamp;
  }[] = [];

  /** When the last run began, 0 before the first one. */
  #ranSince = 0;
  /** When the run that goes on began. */
  #began = Number.POSITIVE_INFINITY;

  constructor(
    readonly paths: WorktreePaths,
    private readonly now: () => EpochMs = Date.now,
    /** Whether the runs' reports name what virtual modules declared. */
    private readonly named: () => boolean = () => true,
  ) {}

  /**
   * Review wave-13 B2: a plugin passed to `createVitest` reaches the root
   * server and the inline projects sharing it, not a project with its own
   * config file, which gets a Vite server of its own. So the stamp goes into
   * the plugin container of every environment of every project server: its
   * `load` stamps the file, then loads it as before. The stat comes before
   * this read and this read before Vite's, so a write after the stat moves
   * the stat, and the check sees it. Idempotent; `stale` attaches first, so
   * a project server added later is stamped from its next load, and what it
   * cached before has no stamp, so it is stale.
   *
   * Row 025-23: the wrapper passes every argument on. Vite 8.4.0 calls
   * `load(id, { withMetadata: true })` and reads `.code` on the result; a
   * one-argument wrapper gave it `null`, and Vitest could not start.
   */
  attach(vitest: Vitest): void {
    for (const environment of environments(vitest)) {
      const container = environment.pluginContainer;
      if (this.#containers.has(container)) continue;
      const reads: Reads = { stamps: new Map(), virtual: new Map() };
      this.#containers.set(container, reads);
      hearHooks(container);
      const load = container.load.bind(container) as Load;
      const stamped: Load = async (id, ...rest) => {
        await this.#stamp(reads, id);
        return load(id, ...rest);
      };
      container.load = stamped as typeof container.load;
      const transform = container.transform.bind(container);
      container.transform = (code, id, ...rest) => {
        const stamp = reads.stamps.get(id);
        if (stamp && !changedBefore(stamp.stat, this.#began)) {
          // Files that are not there yet can match a glob, so its text alone does not decide.
          const source = code.includes("import.meta.glob")
            ? "?"
            : createHash("sha1").update(code).digest("hex");
          stamp.source = (stamp.source ?? source) === source ? source : "?";
        }
        return transform(code, id, ...rest);
      };
    }
  }

  /**
   * Task 001-264: keeps the stamp of every cached module, and of each
   * declared input of a cached virtual module (review wave-13af B2), for the
   * next run's check, before the runner part drops transforms a run in flight
   * may have read. That check compares each one, if read since the run began, with
   * the disk as it does a cached module's stamp, and lets them go.
   */
  hold(vitest: Vitest): void {
    this.attach(vitest);
    for (const environment of environments(vitest)) {
      const reads = this.#containers.get(environment.pluginContainer);
      if (!reads) continue;
      for (const [id, file] of cachedModules(environment)) {
        const stamp = reads.stamps.get(id);
        if (stamp)
          this.#held.push({ stamps: reads.stamps, key: id, file, stamp, loadedAt: stamp.loadedAt });
      }
      // Review wave-13af B2: a virtual module's declared inputs, whose stamps
      // are in its load's own map, taken there by a later check if not yet.
      for (const [id, files] of virtualInputs(environment, this.paths)) {
        const load = reads.virtual.get(id);
        if (!load) continue;
        const { inputs: stamps, loadedAt } = load;
        for (const file of files) {
          this.#held.push({
            stamps,
            key: file,
            file,
            stamp: stamps.get(file),
            loadedAt,
            after: loadedAt,
          });
        }
      }
    }
  }

  /**
   * 032-613, before a run: drops each module outside the worktree whose file
   * a run can write before it loads it, as a build in a `globalSetup` or by the
   * package itself does. Those are the files that changed since the last run
   * began and, as nobody knows better before the first run, all of them.
   */
  dropBuilt(vitest: Vitest): void {
    this.#began = this.now();
    for (const environment of environments(vitest)) {
      const stamps = this.#containers.get(environment.pluginContainer)?.stamps;
      for (const [id, file] of cachedModules(environment)) {
        const changedAt = stamps?.get(id)?.stat.ctimeMs ?? this.#ranSince;
        const module = environment.moduleGraph.getModuleById(id);
        if (module && changedAt >= this.#ranSince && !this.paths.isProjectFile(file))
          environment.moduleGraph.invalidateModule(module);
      }
    }
  }

  /**
   * The hash (sha1) of the bytes `environment`'s container read for module
   * `id`, when it stamped that read (row 015-11: the blob a coverage record
   * names is of these bytes).
   */
  readHash(environment: Environment, id: string): string | undefined {
    return this.#containers.get(environment.pluginContainer)?.stamps.get(id)?.hash;
  }

  /**
   * 032-1374: drops what `environment` holds of `module` if its file has other bytes by now. A
   * test can write a module in each run, and a Vitest that runs on would serve it the text of the
   * run before. Bytes that this run has read already stay known (`#replaced`).
   */
  async refresh(environment: Environment, module: EnvironmentModuleNode): Promise<void> {
    const id = module.id;
    const stamp = id ? this.#containers.get(environment.pluginContainer)?.stamps.get(id) : null;
    if (!stamp || cachedTransform(module) === null) return;
    const stat = await statOrNull(stamp.file);
    if (stat && sameStat(stat, stamp.stat) && !isRacy(stamp.stat, stamp.hashedAt)) return;
    if ((await readStamp(stamp.file))?.hash !== stamp.hash)
      environment.moduleGraph.invalidateModule(module);
  }

  /** What `environment` transformed last for the module `id` (`Stamp.source`). */
  source(environment: Environment, id: string): string | undefined {
    return this.#containers.get(environment.pluginContainer)?.stamps.get(id)?.source;
  }

  async #stamp(reads: Reads, id: string): Promise<void> {
    const file = fileOf(id);
    const loadedAt = this.now();
    if (sourceOf(id, this.paths) === null) reads.virtual.set(id, { loadedAt, inputs: new Map() });
    if (file === null) return;
    const read = await readStamp(file);
    const replaced = reads.stamps.get(id);
    if (replaced && replaced.hash !== read?.hash)
      this.#replaced.push({ stamps: reads.stamps, key: id, stamp: replaced });
    if (read === null) reads.stamps.delete(id);
    else reads.stamps.set(id, { file, ...read, hashedAt: loadedAt, loadedAt });
  }

  /**
   * The project files with a cached module, among those Vite read at or
   * after `loadedSince`, whose bytes on disk differ from the ones read, or
   * which are gone. Each cached module, query variants included, is checked
   * against what its own container read for that module ID, and a file
   * stale in one is named once, for every project and variant. A file whose
   * bytes are unchanged takes its new stat, so a touch is hashed once. A
   * cached module with no stamp is stale, whenever it was read.
   *
   * With `loadedSince`, a run's check after it ends: it also names what an
   * earlier call found moved since that run began loading (task 001-150),
   * and starts the log again, and the stamps `hold` kept read since then
   * (task 001-264), and lets them go, and every other read since then whose
   * module is no longer cached, and those a later load replaced (task 001-343).
   *
   * Without it, before a run, also the files outside the worktree (032-613):
   * one of a linked package can be saved between a listing that loads it and
   * the key of the run, which names the new bytes.
   */
  async stale(vitest: Vitest, loadedSince?: EpochMs): Promise<AbsolutePath[]> {
    this.attach(vitest);
    const since = loadedSince ?? 0;
    const unknownAt = Number.POSITIVE_INFINITY as EpochMs;
    // `stamps.get(key)` is what was read of `file`; without one, a stamp is
    // taken now if `file` changed before `after`, else the read is unknown.
    const checks: {
      readonly stamps: Map<string, Stamp | Missing>;
      readonly key: string;
      readonly file: AbsolutePath;
      readonly after?: EpochMs | undefined;
      /** A stamp `hold` kept, compared whatever `stamps` holds now. */
      readonly held?: Stamp | Missing;
    }[] = [];
    for (const environment of environments(vitest)) {
      const reads = this.#containers.get(environment.pluginContainer);
      if (!reads) continue;
      for (const [id, file] of cachedModules(environment)) {
        const stamps = reads.stamps;
        if ((stamps.get(id)?.loadedAt ?? unknownAt) >= since)
          checks.push({ stamps, key: id, file });
      }
      for (const [id, files] of virtualInputs(environment, this.paths)) {
        const load = reads.virtual.get(id);
        if ((load?.loadedAt ?? unknownAt) < since) continue;
        for (const file of files) {
          checks.push({
            stamps: load?.inputs ?? new Map(),
            key: file,
            file,
            after: load?.loadedAt,
          });
        }
      }
    }
    if (loadedSince !== undefined) {
      this.#ranSince = loadedSince;
      this.#began = Number.POSITIVE_INFINITY;
      const checked = new Set(checks.map(({ stamps, key }) => stamps.get(key)));
      for (const { stamps, key, file, stamp, loadedAt, after } of this.#held) {
        // A virtual input with no stamp at `hold` takes the one the check before the drop took.
        const held = stamp ?? stamps.get(key);
        if (loadedAt < since || (held && checked.has(held))) continue;
        checked.add(held);
        checks.push(held ? { stamps, key, file, held } : { stamps, key, file, after });
      }
      this.#held = [];
      // Task 001-343: a read whose transform was in flight when the runner part
      // dropped its module. Vite returns that transform to the run but never
      // caches it, so neither `hold` nor the loop above found it.
      for (const environment of environments(vitest)) {
        const reads = this.#containers.get(environment.pluginContainer);
        if (!reads) continue;
        for (const [key, stamp] of reads.stamps) {
          if (stamp.loadedAt < since || checked.has(stamp)) continue;
          checked.add(stamp);
          checks.push({ stamps: reads.stamps, key, file: stamp.file, held: stamp });
        }
      }
      for (const { stamps, key, stamp } of this.#replaced) {
        if (stamp.loadedAt < since || checked.has(stamp)) continue;
        checked.add(stamp);
        checks.push({ stamps, key, file: stamp.file, held: stamp });
      }
      this.#replaced = [];
    }
    // One stat and at most one hash per file, however many modules read it.
    const stats = new Map<AbsolutePath, Promise<FileStat | null>>();
    const hashes = new Map<AbsolutePath, Promise<Hashed | null>>();
    const statOnce = (file: AbsolutePath) => memo(stats, file, () => statOrNull(file));
    const hashOnce = (file: AbsolutePath) =>
      memo(hashes, file, async () => {
        const hashedAt = this.now();
        const read = await readStamp(file);
        return read && { ...read, hashedAt };
      });
    const moved = await mapConcurrent(checks, async ({ stamps, key, file, after, held }) => {
      const stamp = held ?? stamps.get(key);
      const stat = await statOnce(file);
      if (!stamp) {
        if (after === undefined) return unknownAt;
        if (stat === null) {
          if (!this.named() || !missingSince(file, after)) return after;
          stamps.set(key, { file, stat, loadedAt: after });
          return null;
        }
        if (!changedBefore(stat, after)) return after;
        const read = await hashOnce(file);
        if (read === null) return after;
        stamps.set(key, { file, ...read, loadedAt: after });
        return null;
      }
      if (stamp.stat === null) return stat === null ? null : stamp.loadedAt;
      if (stat && sameStat(stat, stamp.stat) && !isRacy(stamp.stat, stamp.hashedAt)) return null;
      const read = await hashOnce(file);
      if (read === null || read.hash !== stamp.hash) return stamp.loadedAt;
      // A load meanwhile (a run in flight) stamped what it read; that stamp stays.
      if (stamps.get(key) === stamp)
        stamps.set(key, { ...stamp, ...read, loadedAt: stamp.loadedAt });
      return null;
    });
    const found = new Set<AbsolutePath>();
    checks.forEach(({ file }, i) => {
      const loadedAt = moved[i];
      if (loadedAt === null || loadedAt === undefined) return;
      found.add(file);
      this.#moved.push({ file, loadedAt });
    });
    if (loadedSince !== undefined) {
      for (const m of this.#moved) if (m.loadedAt >= loadedSince) found.add(m.file);
      this.#moved = [];
    }
    // 032-613: what a run read outside the worktree is the caller's to judge,
    // by the folder's digest. A package can write such a file in each run.
    const named = (file: AbsolutePath) =>
      loadedSince === undefined || this.paths.isProjectFile(file);
    return [...found].filter(named).sort();
  }
}

/**
 * Invalidates the stale files of `stamps` in `vitest`, every module that
 * names one included (a `\0` ID is not among its file's modules); returns
 * them.
 */
export async function invalidateStale(
  vitest: Vitest,
  stamps: SourceStamps,
  loadedSince?: EpochMs,
): Promise<AbsolutePath[]> {
  const stale = await stamps.stale(vitest, loadedSince);
  if (stale.length === 0) return stale;
  for (const file of stale) vitest.invalidateFile(file);
  const files = new Set<AbsolutePath>(stale);
  for (const environment of environments(vitest)) {
    const graph = environment.moduleGraph;
    for (const [id, file] of cachedModules(environment)) {
      const module = graph.getModuleById(id);
      if (files.has(file) && module) graph.invalidateModule(module);
    }
    for (const [id, inputs] of virtualInputs(environment, stamps.paths)) {
      const module = graph.getModuleById(id);
      if (inputs.some((file) => files.has(file)) && module) graph.invalidateModule(module);
    }
  }
  return stale;
}

export type Environment = Vitest["projects"][number]["vite"]["environments"][string];

/** Every environment of every project server, once each. */
export function environments(vitest: Vitest): Set<Environment> {
  return new Set(vitest.projects.flatMap((p) => Object.values(p.vite.environments)));
}

/** Each module ID with a cached transform in `environment` that names a file, and that file. */
function cachedModules(environment: Environment): Map<string, AbsolutePath> {
  const modules = new Map<string, AbsolutePath>();
  for (const [id, module] of environment.moduleGraph.idToModuleMap) {
    const file = cachedTransform(module) === null ? null : fileOf(id);
    if (file !== null) modules.set(id, file);
  }
  return modules;
}

/**
 * Each cached virtual module of `environment` (its ID names no project file)
 * and the project files it declared it read: its imports without a
 * transform of their own.
 */
function virtualInputs(
  environment: Environment,
  paths: WorktreePaths,
): Map<string, AbsolutePath[]> {
  const declared = virtualModules(environment, paths, false);
  return new Map([...declared].map(([id, inputs]) => [id, [...inputs.keys()]]));
}

/**
 * `virtualInputs`, with each file whether the module's code imports it: one
 * that it does not is a file its plugin read or looked for. With `dropped`,
 * also the modules whose code is no longer cached, where `null` says that
 * this is not known.
 */
export function virtualModules(
  environment: Environment,
  paths: WorktreePaths,
  dropped: boolean,
): Map<string, Map<AbsolutePath, boolean | null>> {
  const found = new Map<string, Map<AbsolutePath, boolean | null>>();
  for (const [id, module] of environment.moduleGraph.idToModuleMap) {
    const transform = cachedTransform(module);
    if ((transform === null && !dropped) || sourceOf(id, paths) !== null) continue;
    const deps = [...(transform?.deps ?? []), ...(transform?.dynamicDeps ?? [])];
    const inputs = new Map<AbsolutePath, boolean | null>();
    for (const imported of module.importedModules) {
      const file = cachedTransform(imported) === null ? sourceOf(imported.id ?? "", paths) : null;
      if (file === null) continue;
      inputs.set(file, transform && deps.some((dep) => isUrlOf(imported, dep)));
    }
    if (inputs.size > 0) found.set(id, inputs);
  }
  return found;
}

/** Whether `dep`, as a module's code has it, made `module`: Vite ends its URL as its file ends. */
export function isUrlOf(module: { readonly url: string; readonly id: string | null }, dep: string) {
  const [path = "", ...query] = dep.split(/(?=[?#])/);
  const ext = extname((module.id ?? "").replace(/[?#].*$/s, ""));
  return module.url === dep || module.url === [path, ext, ...query].join("");
}

/**
 * The project file a module ID names: without its query or hash, as Vite's
 * `cleanUrl`, and without the `\0` a plugin marks a virtual ID with. `null`
 * when it names none.
 */
export function sourceOf(id: string, paths: WorktreePaths): AbsolutePath | null {
  const file = fileOf(id);
  return file !== null && paths.isProjectFile(file) ? file : null;
}

/** The same for any file, also outside the worktree, but for installed packages. */
function fileOf(id: string): AbsolutePath | null {
  const file = id.replace(/^\0/, "").replace(/[?#].*$/s, "") as AbsolutePath;
  return file.startsWith("/") && !file.includes("/node_modules/") ? file : null;
}

function memo<K, V>(cache: Map<K, Promise<V>>, key: K, compute: () => Promise<V>): Promise<V> {
  let value = cache.get(key);
  if (value === undefined) {
    value = compute();
    cache.set(key, value);
  }
  return value;
}
