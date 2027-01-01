import { realpathSync } from "node:fs";
import { basename, dirname, join, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { compare } from "../../core/fs/compare.js";
import type { WorktreePaths } from "../../core/fs/worktree-paths.js";
import type { AbsolutePath } from "../../core/types/common.js";
import { ConfigChildren } from "./config-children.js";
import { COPY, folderNow, type Kind, Look, statOf } from "./config-looks.js";

/*
 * Row 032-1360: what a Vitest configuration reads from the project while it
 * is loaded, beside the modules that Vite bundles into it. Vitest reads it
 * once, so a change needs a new instance and a new key, as an env file does
 * (032-1096). Only the process of a runner host can see it (`env-loaded.ts`).
 *
 * Each call is kept with what it found (`config-looks.ts`). The load is true
 * while that is what is there, whoever wrote it, and only then does a result
 * count. Else the process is replaced: the configuration can have put what it
 * read into a variable, or Node keeps a module that read it.
 */

/** What the configuration of one instance read, and nobody else did for it. */
export interface ConfigReads {
  /** Read, or loaded by Node as a module. Or asked for and not there: each of them counts by its bytes. */
  readonly files: ReadonlySet<AbsolutePath>;
  /** Asked for alone, and there: a file or a folder that may not go away. */
  readonly present: ReadonlySet<AbsolutePath>;
  /** Each listed folder, with a digest of the names in it. */
  readonly listed: ReadonlyMap<AbsolutePath, string>;
  /** Of the files, what a module of Node's read: only a new process reads it again. */
  readonly kept: ReadonlySet<AbsolutePath>;
  /** What the configuration wrote itself: no name of a folder counts for it. */
  readonly made: ReadonlySet<AbsolutePath>;
  /** What the calls for each of them found, in their order. */
  readonly looks: ReadonlyMap<AbsolutePath, readonly Look[]>;
  /** Files that one call read as they are now and an earlier one otherwise: what those read. */
  readonly apart: ReadonlyMap<AbsolutePath, readonly (string | null)[]>;
  /** The configurations that each of them is for. Without an entry: every one. */
  readonly by: ReadonlyMap<AbsolutePath, ReadonlySet<AbsolutePath>>;
}

export const NO_READS: ConfigReads = {
  files: new Set(),
  present: new Set(),
  listed: new Map(),
  kept: new Set(),
  made: new Set(),
  looks: new Map(),
  apart: new Map(),
  by: new Map(),
};

/** Who called, by the files of the stack. */
interface Caller {
  /** The configuration, or a module of the project that it loaded; else a package. */
  readonly project: boolean;
  /** The configurations and modules of the project among them, joined. Empty: only a package. */
  readonly from: string;
}

const MODULES = `${sep}node_modules${sep}`;
/** Vite and Vitest, and the packages that read files for them: their own reads say nothing of a configuration. */
const CORE =
  /^(?:vite|vitest|rolldown|rollup|esbuild|tinyglobby|fdir|picomatch|postcss|lightningcss|tinyexec|std-env|@(?:vitest|rolldown|rollup|esbuild|oxc-project)\/.+)$/;
/** Squeal's own code: `dist` of a bundle, or these three folders of `src`, or of a build in many files. */
const HERE = dirname(dirname(fileURLToPath(import.meta.url)));
const OWN = [`${HERE}${sep}`, join(dirname(HERE), "core", sep), join(dirname(HERE), "cli", sep)];
/** The wrappers above each read, in the source; a bundle has them in one file with the rest. */
const WRAPPERS = /(?:vitest[\\/](?:config-reads|env-loaded)\.ts|observe[\\/]fs\.cjs)$/;
const RECORDER = /[\\/]observe[\\/](?:fs|recorder|preloads|spawn)\.cjs$/;
/** What the system makes up at each read. */
const SYSTEM = /^\/(?:proc|sys|dev)\//;

function packageOf(file: string): string {
  const [scope = "", name = ""] = file
    .slice(file.lastIndexOf(MODULES) + MODULES.length)
    .split(sep, 2);
  return scope.startsWith("@") ? `${scope}/${name}` : scope;
}

/** The files of the stack, also of the functions that wait for this one. */
function stackFiles(): string[] {
  const { stackTraceLimit, prepareStackTrace } = Error;
  try {
    Error.stackTraceLimit = 200;
    Error.prepareStackTrace = (_, sites) => sites.map((site) => site.getFileName() ?? "");
    const files = new Error().stack as unknown;
    return Array.isArray(files) ? files : [];
  } finally {
    Error.stackTraceLimit = stackTraceLimit;
    if (prepareStackTrace === undefined) Reflect.deleteProperty(Error, "prepareStackTrace");
    else Error.prepareStackTrace = prepareStackTrace;
  }
}

/** `null`: Vite, Vitest, Node or Squeal for itself. `copies`: the original of each copy. */
export function callerOf(
  files: readonly string[],
  copies: ReadonlyMap<AbsolutePath, AbsolutePath> = new Map(),
): Caller | null {
  let other = false;
  let past = false;
  const from = new Set<AbsolutePath>();
  for (const name of files) {
    if (name === "" || name.startsWith("node:")) continue;
    const file = name.startsWith("file:") ? fileURLToPath(name) : name;
    if (OWN.some((own) => file.startsWith(own))) {
      // Squeal asked for it, or started Vitest: whoever called Squeal is no configuration.
      if (past || (file.endsWith(".ts") && !WRAPPERS.test(file))) break;
      continue;
    }
    // Another Squeal's, around this process: what it reads for itself.
    if (RECORDER.test(file)) {
      if (past) continue;
      return null;
    }
    past = true;
    if (COPY.test(file)) from.add(copies.get(file) ?? file);
    else if (file.includes(MODULES)) other ||= !CORE.test(packageOf(file));
    else if (file.startsWith(sep)) from.add(file);
  }
  if (from.size === 0 && !other) return null;
  return { project: from.size > 0, from: [...from].join("\0") };
}

/** Records one start at a time. */
export class ConfigRecorder {
  /** While it records. */
  #root: AbsolutePath | null = null;
  #last: AbsolutePath | null = null;
  #busy = false;
  readonly #read = new Set<AbsolutePath>();
  readonly #asked = new Set<AbsolutePath>();
  /** Listed folders, and whether with all below. */
  readonly #listed = new Map<AbsolutePath, boolean>();
  readonly #written = new Set<AbsolutePath>();
  readonly #kept = new Set<AbsolutePath>();
  /** Modules that Node loaded, and keeps, with what it found in them. */
  readonly #loaded = new Map<AbsolutePath, Look>();
  /** Of these, those that neither a configuration nor a package asked for. */
  readonly #foreign = new Set<AbsolutePath>();
  /** Modules outside the worktree that Node loaded while it recorded. */
  readonly #outside = new Set<AbsolutePath>();
  /** Who read each of them: one `Caller.from` for each call that differs. */
  readonly #from = new Map<AbsolutePath, Set<string>>();
  readonly #copies = new Map<AbsolutePath, AbsolutePath>();
  /** By file, and by caller and kind, the last one at the end. */
  readonly #looks = new Map<AbsolutePath, Map<string, Look>>();

  /** When the last start began. */
  since = 0;

  /** The processes that it starts meanwhile. */
  readonly children = new ConfigChildren();

  /** Records no more. What it has stays until the next start. */
  end(): void {
    this.#root = null;
  }

  /** What only a kept module read stays: it reads nothing again in this process. */
  start(root: AbsolutePath): void {
    // One process has one worktree; only tests of Squeal have more.
    if (this.#last !== root)
      for (const set of [this.#kept, this.#loaded, this.#foreign, this.#outside, this.#looks])
        set.clear();
    this.#root = this.#last = root;
    this.since = Date.now();
    for (const set of [this.#read, this.#asked, this.#listed])
      for (const path of set.keys()) if (!this.#kept.has(path)) set.delete(path);
    for (const path of this.#from.keys()) if (!this.#kept.has(path)) this.#from.delete(path);
    for (const [path, looks] of this.#looks) {
      for (const [key, look] of looks) if (!look.kept) looks.delete(key);
      if (looks.size === 0) this.#looks.delete(path);
    }
    this.#written.clear();
    this.#copies.clear();
    this.children.clear();
  }

  get active(): boolean {
    return this.#root !== null && !this.#busy;
  }

  /** Whether the callback of a call with this argument can read more: never one below `node_modules`. */
  follows(path: unknown): boolean {
    return typeof path !== "string" || !path.includes(MODULES);
  }

  /** Whether a read of `file` may be an input now. */
  wants(file: AbsolutePath): boolean {
    return (
      this.#root !== null &&
      !this.#busy &&
      // Somebody can ask for a whole text, in case it is a path.
      !/\0|[^\\/]{256}/.test(file) &&
      !`${file}${sep}`.includes(MODULES) &&
      !`${file}${sep}`.startsWith(join(this.#root, ".git", sep)) &&
      !COPY.test(file) &&
      !SYSTEM.test(file)
    );
  }

  /** A call of `fs`: `kind` as `wrapFs` has it, `name` its function. `marked`: a caller that the stack no longer shows. */
  record(kind: string, name: string, file: AbsolutePath, marked?: Caller): void {
    if (!this.wants(file)) return;
    const caller = marked ?? this.caller();
    if (caller === null) return;
    // A package looks through whole trees, and at places of the machine.
    if (!caller.project && (kind === "l" || kind === "r" || !this.#inside(file))) return;
    let how: Kind | null = null;
    if (kind === "w") this.#written.add(file);
    else if (kind === "l" || kind === "r") {
      const all = kind === "r" || this.#listed.get(file) === true;
      this.#listed.set(file, all);
      how = all ? "all" : "names";
    } else if (kind === "f" && !name.startsWith("realpath")) {
      this.#read.add(file);
      how = "bytes";
    } else if (caller.project || statOf(file) === undefined) {
      this.#asked.add(file);
      how = "there";
    } else return;
    // A new instance asks again, but not for a module that Node keeps, whoever waited for its load.
    const again = caller.project && !caller.from.split("\0").some((f) => this.#loaded.has(f));
    if (!again) this.#kept.add(file);
    this.#by(file, caller.from);
    if (how !== null)
      this.#keep(this.#found(file, how, caller.from, !again), `${how}\0${caller.from}`);
  }

  /** What the call that follows finds. */
  #found(file: AbsolutePath, kind: Kind, from: string, kept: boolean): Look {
    this.#busy = true;
    try {
      return new Look(file, kind, from, kept);
    } finally {
      this.#busy = false;
    }
  }

  /** As the last one of its file, in place of an earlier one under `key`. */
  #keep(look: Look, key: string): void {
    const looks = this.#looks.get(look.file) ?? new Map<string, Look>();
    looks.delete(key);
    this.#looks.set(look.file, looks.set(key, look));
  }

  /** A module that Node loads for the configuration, or looks for. */
  loads(file: AbsolutePath, parent: AbsolutePath | null): void {
    if (!this.wants(file) || OWN.some((own) => file.startsWith(own))) return;
    if (!this.#inside(file)) {
      this.#outside.add(file);
      return;
    }
    // Node reads it once. A later call gets what the first one did.
    const look = this.#loaded.get(file) ?? this.#found(file, "bytes", "", true);
    this.#loaded.set(file, look);
    const caller = parent === null ? null : callerOf([parent], this.#copies);
    // Vite's own, as `postcss.config.js`. It loads some of them while nobody waits for it, so what
    // is there at the end of a start is chance.
    if (caller === null) {
      this.#foreign.add(file);
      return;
    }
    this.#read.add(file);
    this.#kept.add(file);
    this.#by(file, caller.from);
    this.#keep(look, `module\0${caller.from}`);
  }

  /** Vite writes `text`, its copy of a configuration, to `file`. Its source map names the original. */
  copies(file: AbsolutePath, text: string): void {
    if (this.#root === null || !COPY.test(file)) return;
    const map = /\n\/\/# sourceMappingURL=data:[^,\n]*;base64,([\w+/=]+)\s*$/.exec(text)?.[1];
    if (map === undefined) return;
    try {
      const { sources } = JSON.parse(Buffer.from(map, "base64").toString("utf8"));
      const named = (path: string) => basename(file).startsWith(`${basename(path)}.`);
      const own = (sources as string[]).filter(named);
      // With two of that name nobody knows, so what it reads is for every project.
      if (own.length === 1 && own[0]) this.#copies.set(file, own[0]);
    } catch {
      // Another Vite than we know.
    }
  }

  #by(file: AbsolutePath, from: string): void {
    const known = this.#from.get(file) ?? new Set();
    this.#from.set(file, known.add(from));
  }

  /**
   * Of a global setup, whose files are `closure`: what it read that is there by its bytes, or was
   * not there. `since`: what changed after that, a process of the setup itself wrote.
   */
  readBy(closure: ReadonlySet<AbsolutePath>, since: number): Map<AbsolutePath, Look[]> {
    const out = new Map<AbsolutePath, Look[]>();
    for (const [file, calls] of this.#from) {
      if (closure.has(file) || this.#written.has(file)) continue;
      const names = [...calls].flatMap((from) => from.split("\0"));
      // A module of Node's stands for whoever loaded it.
      const mine = (name: string, open: Set<string>): boolean =>
        closure.has(name) ||
        (!open.has(name) &&
          this.#loaded.has(name) &&
          [...(this.#from.get(name) ?? [])].some((from) =>
            from.split("\0").some((next) => mine(next, new Set([...open, name]))),
          ));
      if (!names.some((name) => mine(name, new Set()))) continue;
      const stat = statOf(file);
      const looks = [...(this.#looks.get(file)?.values() ?? [])];
      if (stat === undefined) out.set(file, looks);
      else if (stat?.isFile() && this.#read.has(file) && stat.ctimeMs < since) {
        out.set(realpathSync(file), []);
        out.set(file, looks);
      }
    }
    return out;
  }

  /** The configurations that `file` is for, through the modules that they load. `null`: every one. */
  #readers(
    file: AbsolutePath,
    configs: ReadonlySet<AbsolutePath>,
    open = new Set<AbsolutePath>(),
  ): Set<AbsolutePath> | null {
    const out = new Set<AbsolutePath>();
    open.add(file);
    for (const from of this.#from.get(file) ?? [""]) {
      const names = from.split("\0");
      const own = names.filter((name) => configs.has(name));
      if (own.length > 0) {
        for (const name of own) out.add(name);
        continue;
      }
      if (from !== "" && names.every((name) => this.#foreign.has(name))) continue;
      // A module, for whoever loaded it. Nobody knows of a package.
      const modules = names.filter((name) => this.#from.has(name));
      if (modules.length === 0) return null;
      for (const name of modules) {
        if (open.has(name)) continue;
        const readers = this.#readers(name, configs, open);
        if (readers === null) return null;
        for (const reader of readers) out.add(reader);
      }
    }
    return out;
  }

  /**
   * Of `files`, those that not only a program read which this process had before the configuration,
   * as one of `NODE_OPTIONS=--import`: nothing that the configuration loaded, and not in the
   * worktree. It can read at any time, under other names in each process.
   */
  #own(files: Iterable<AbsolutePath>): AbsolutePath[] {
    const strange = this.#strangers();
    return [...files].filter((file) =>
      [...(this.#from.get(file) ?? [""])].some((from) => !from.split("\0").every(strange)),
    );
  }

  /** The calls for `file`, without those of such a program alone. */
  #looksAt(file: AbsolutePath): Look[] {
    const strange = this.#strangers();
    return [...(this.#looks.get(file)?.values() ?? [])].filter(
      (look) => look.from === "" || !look.from.split("\0").every(strange),
    );
  }

  #strangers(): (name: AbsolutePath) => boolean {
    const originals = new Set(this.#copies.values());
    return (name) =>
      name !== "" &&
      !this.#inside(name) &&
      !this.#outside.has(name) &&
      !originals.has(name) &&
      !COPY.test(name);
  }

  /** Who asks now, for a callback that runs later without this stack. */
  caller(): Caller | null {
    return this.#root === null ? null : callerOf(stackFiles(), this.#copies);
  }

  #inside(file: AbsolutePath): boolean {
    return this.#root !== null && file.startsWith(`${this.#root}${sep}`);
  }

  /** `null`: nobody can tell. A file that is not there counts by its bytes. */
  #countsBy(file: AbsolutePath): Kind | null {
    const stat = statOf(file);
    if (stat === null) return null;
    return stat === undefined || (this.#read.has(file) && !stat.isDirectory()) ? "bytes" : "there";
  }

  /** The file behind a link: an edit there is an edit too. */
  #behind(file: AbsolutePath): AbsolutePath | null {
    const real = realpathSync(file);
    return real === file || `${real}${sep}`.includes(MODULES) ? null : real;
  }

  /**
   * What the start read, without what it wrote itself. `known`: inputs of the instance already.
   * `configs`: the configuration files of its projects.
   */
  stop(
    known: ReadonlySet<AbsolutePath> = new Set(),
    configs: ReadonlySet<AbsolutePath> = new Set(),
  ): ConfigReads {
    const by = new Map<AbsolutePath, ReadonlySet<AbsolutePath>>();
    const narrow = (file: AbsolutePath, as = file) => {
      const readers = this.#readers(file, configs);
      if (readers !== null) by.set(as, readers);
    };
    const files = new Set<AbsolutePath>();
    const present = new Set<AbsolutePath>();
    const listed = new Map<AbsolutePath, string>();
    const looks = new Map<AbsolutePath, Look[]>();
    this.#busy = true;
    try {
      for (const file of this.#own(new Set([...this.#read, ...this.#asked]))) {
        if (this.#written.has(file) || known.has(file)) continue;
        const how = this.#countsBy(file);
        // The worktree itself is there as long as anyone asks.
        if (how === "there" && file !== this.#root) present.add(file);
        if (how !== "bytes") continue;
        files.add(file);
        const real = statOf(file) && this.#behind(file);
        if (!real || known.has(real)) continue;
        files.add(real);
        // It can be an input by its own name too, for somebody else.
        if (!this.#from.has(real)) narrow(file, real);
        if (this.#kept.has(file)) this.#kept.add(real);
      }
      const folders = this.#own(this.#listed.keys());
      for (const dir of folders) {
        const names = folderNow(dir, this.#listed.get(dir) === true, this.#written);
        if (names !== null) listed.set(dir, names);
      }
      for (const file of new Set([...files, ...present, ...folders]))
        looks.set(file, this.#looksAt(file));
      for (const file of [...files, ...present, ...listed.keys()])
        if (this.#from.has(file)) narrow(file);
    } finally {
      this.#busy = false;
      this.#root = null;
    }
    const [kept, made] = [new Set(this.#kept), new Set(this.#written)];
    return { files, present, listed, kept, by, made, looks, apart: new Map() };
  }
}

/** Of `reads`, what is for one of `configs`. */
export function readsFor(
  reads: ConfigReads,
  configs: readonly (AbsolutePath | undefined)[],
): ConfigReads {
  const theirs = (file: AbsolutePath) => {
    const by = reads.by.get(file);
    return by === undefined || configs.some((config) => config !== undefined && by.has(config));
  };
  return {
    ...reads,
    files: new Set([...reads.files].filter(theirs)),
    present: new Set([...reads.present].filter(theirs)),
    listed: new Map([...reads.listed].filter(([dir]) => theirs(dir))),
    apart: new Map([...reads.apart].filter(([file]) => theirs(file))),
  };
}

/** Of `looks`, each path where a call would now find something else. */
export function movedSince(
  looks: ReadonlyMap<AbsolutePath, readonly Look[]>,
  made?: ReadonlySet<AbsolutePath>,
): AbsolutePath[] {
  return [...looks].flatMap(([file, all]) => (all.every((look) => look.holds(made)) ? [] : [file]));
}

/**
 * The configuration was loaded anew because files had moved, and some moved
 * again: the load itself writes them, as with two projects that each start the
 * same generator. Where the last call found what is there now, the load is as
 * true as any other will be. Its key says what the earlier calls read.
 */
export function movedByItself(reads: ConfigReads): ConfigReads {
  const looks = new Map(reads.looks);
  const apart = new Map<AbsolutePath, readonly (string | null)[]>();
  for (const [file, all] of reads.looks) {
    const last = all.at(-1);
    const earlier = all.filter((look) => !look.holds(reads.made));
    if (last === undefined || earlier.length === 0 || earlier.includes(last)) continue;
    // What a folder had, or that a file was not there yet, is as new a name in each load.
    if (earlier.some((look) => look.blob === undefined)) continue;
    looks.set(file, [last]);
    apart.set(
      file,
      earlier.map((look) => look.blob ?? null),
    );
  }
  return { ...reads, looks, apart };
}

/** Of `reads`, the blob id of each file that every call read as it is now, `null` for an absent one. */
export function blobsOf(reads: ConfigReads): Map<AbsolutePath, string | null> {
  const out = new Map<AbsolutePath, string | null>();
  for (const file of reads.files) {
    const looks = reads.looks.get(file) ?? [];
    const last = looks.at(-1)?.blob;
    if (last !== undefined && looks.every((look) => look.holds(reads.made))) out.set(file, last);
  }
  return out;
}

/** The part of the key that says what is there, `null` for a configuration that asked for nothing. */
export function foundBy(reads: ConfigReads, paths: WorktreePaths) {
  if (reads.present.size + reads.listed.size + reads.apart.size === 0) return null;
  const name = (file: AbsolutePath) => paths.toRelative(file) ?? file;
  return {
    present: [...reads.present].map(name).sort(compare),
    listed: Object.fromEntries([...reads.listed].map(([dir, names]) => [name(dir), names])),
    ...(reads.apart.size === 0
      ? {}
      : { apart: Object.fromEntries([...reads.apart].map(([file, read]) => [name(file), read])) }),
  };
}

/**
 * The names of `reads.files` for `RunnerEnvironment.optionalFiles`. One outside
 * the worktree has its absolute path: the same in each worktree of this machine.
 */
export function namesOf(reads: ConfigReads, paths: WorktreePaths): string[] {
  return [...reads.files].map((file) => paths.toRelative(file) ?? file);
}
