import { existsSync, readlinkSync, realpathSync, statSync } from "node:fs";
import { basename, dirname, isAbsolute, join, resolve } from "node:path";
import type { DevEnvironment } from "vite";
import type { TestProject, Vitest } from "vitest/node";
import type { WorktreePaths } from "../../core/fs/worktree-paths.js";
import type { AbsolutePath } from "../../core/types/common.js";
import type { TestFileRef } from "../../core/types/keys.js";
import { ComputedImports } from "./computed-imports.js";
import { resolutionCandidates } from "./graph.js";
import type { OutsideImports } from "./outside-imports.js";
import { importsNothing, type Served } from "./own-modules.js";
import { resolveExtensions } from "./project.js";
import type { SourceStamps } from "./sources.js";
import { fileOfUrl } from "./urls.js";

/** What a worker asks for a module: the same function in every project that shares a server. */
type Fetcher = (
  url: string,
  importer: string | undefined,
  environment: DevEnvironment,
  ...rest: unknown[]
) => Promise<unknown>;

/** An import that found no file, or one that another file can take over. */
interface Looked {
  /** Every path that would have resolved it or would now, or the one file that is there and did not load. */
  readonly paths: readonly AbsolutePath[];
  /** Of `paths`, those that were not there. */
  readonly missed: ReadonlySet<AbsolutePath>;
  /** The path outside the worktree that the import meant (032-1337). */
  readonly sought: AbsolutePath | null;
  readonly importer: string | undefined;
  readonly environment: DevEnvironment;
}

/** Files that some imports of a run looked for or loaded, and every file above those imports. */
interface Asked {
  readonly paths: Iterable<AbsolutePath>;
  readonly missed: ReadonlySet<AbsolutePath>;
  readonly sought: AbsolutePath | null;
  readonly loaded: boolean;
  readonly above: ReadonlySet<AbsolutePath>;
}

/** What a test file read through imports that no transform names. */
export interface ImportReads {
  readonly paths: Set<AbsolutePath>;
  /** Looked for and not there (032-957). In `paths` too if another import found it. */
  readonly missed: Set<AbsolutePath>;
  /** Paths outside the worktree that an import meant, loaded or not, as it spelled them (032-1337). */
  readonly sought?: Set<AbsolutePath>;
  /** Of `paths`, those it loaded. */
  readonly modules: Set<AbsolutePath>;
  /** Reads with evidence independent of the late module walk. */
  readonly other: Set<AbsolutePath>;
}

/**
 * Row 032-609: the imports of a run that found no file. A specifier that the
 * test computes stands in no transform, so no closure names its missing
 * target, and the worker asks Vite for it, so the recorder sees no read
 * either. Without its paths the pass of a test that expects the import to
 * fail stays when the file appears. Row 032-621: nor does anything name the
 * file such an import did find (`ComputedImports`).
 */
export class RuntimeImports {
  readonly #wrappers = new WeakMap<Fetcher, Fetcher>();
  readonly #ours = new WeakSet<Fetcher>();
  readonly #computed = new ComputedImports();
  #looked: Looked[] = [];
  #served = new Map<AbsolutePath, Served[]>();

  constructor(
    private readonly paths: WorktreePaths,
    private readonly outside: OutsideImports,
    /** Of the current instance. */
    private readonly sources: () => Pick<SourceStamps, "refresh" | "source">,
  ) {}

  /** Before each run: a project server can come later. A Vitest without this function is left alone. */
  attach(vitest: Vitest): void {
    this.#looked = [];
    this.#served = new Map();
    this.#computed.clear();
    for (const project of vitest.projects) {
      const owner = project as TestProject & { _fetcher?: Fetcher };
      const fetch = owner._fetcher;
      if (typeof fetch !== "function" || this.#ours.has(fetch)) continue;
      const wrapper = this.#wrappers.get(fetch) ?? this.#watch(fetch, project);
      this.#wrappers.set(fetch, wrapper);
      this.#ours.add(wrapper);
      owner._fetcher = wrapper;
    }
  }

  #watch(fetch: Fetcher, project: TestProject): Fetcher {
    const { root } = project.config;
    const extensions = resolveExtensions(project);
    return async (url, importer, environment, ...rest) => {
      const at = process.hrtime.bigint();
      if (importer !== undefined) await this.#refresh(url, root, importer, environment);
      let served: { readonly id?: string };
      try {
        served = (await fetch(url, importer, environment, ...rest)) as typeof served;
      } catch (error) {
        const paths = [...spelled(url, root), ...this.#beside(url, importer)]
          // A file that is there failed for what it holds.
          .flatMap((path) => (isFile(path) ? [path] : resolutionCandidates(path, extensions)))
          .flatMap(led)
          .filter((path) => this.paths.isProjectFile(path));
        this.#look(paths, this.#sought(url, root), importer, environment);
        throw error;
      }
      this.outside.served(url, served, importer, environment);
      // None for an external module, which Node loads where the recorder sees it, nor for one
      // that the worker holds: this run asked for it before.
      if (importer !== undefined && served.id !== undefined) {
        const source = this.sources().source(environment, served.id);
        const alone = importsNothing(environment, served.id);
        this.#note(fileOfUrl(served.id), { at, source, alone });
        if (!this.#computed.note(served.id, importer, environment)) return served;
        const file = fileOfUrl(served.id);
        const paths = this.#targets(url, root).flatMap((target) =>
          deciding(target, file, extensions),
        );
        this.#look(paths, this.#sought(url, root), importer, environment);
      } else if (importer !== undefined) {
        // The worker has the module, or Node loads it: nobody knows of which bytes it is.
        for (const file of this.#targets(url, root)) {
          this.#note(file, { at, source: undefined, alone: false });
        }
      }
      return served;
    };
  }

  /** Of an import by a computed name or below one: the test can have just written that file (032-1374). */
  async #refresh(url: string, root: string, importer: string, environment: DevEnvironment) {
    const { moduleGraph } = environment;
    for (const file of this.#targets(url, root)) {
      for (const module of moduleGraph.getModulesByFile(file) ?? []) {
        if (this.#computed.plain(module, importer, environment)) continue;
        await this.sources().refresh(environment, module);
      }
    }
  }

  #note(file: AbsolutePath | null, answer: Served): void {
    if (file === null || !this.paths.isProjectFile(file)) return;
    const answers = this.#served.get(file);
    if (answers) answers.push(answer);
    else this.#served.set(file, [answer]);
  }

  /** What Vite answered in this run, by the file of the module. */
  served(): ReadonlyMap<AbsolutePath, readonly Served[]> {
    return this.#served;
  }

  /** What is missing is asked now: the run can make it later. */
  #look(
    paths: readonly AbsolutePath[],
    sought: AbsolutePath | null,
    importer: string | undefined,
    environment: DevEnvironment,
  ): void {
    if (paths.length === 0) return;
    const missed = new Set(paths.filter((path) => !existsSync(path)));
    this.#looked.push({ paths, missed, sought, importer, environment });
  }

  #targets(url: string, root: string): AbsolutePath[] {
    return spelled(url, root).filter((target) => this.paths.isProjectFile(target));
  }

  /**
   * An import of a module outside the worktree that Vite found nothing for stays as it is written.
   * In a worktree file the closure names it.
   */
  #beside(url: string, importer: string | undefined): AbsolutePath[] {
    const from = importer === undefined ? null : fileOfUrl(importer);
    if (from === null || !/^\.\.?\//.test(url) || this.paths.toRelative(from) !== null) return [];
    return [resolve(dirname(from), url.replace(/[?#].*$/s, ""))];
  }

  /**
   * Row 032-1337: an absolute URL that means a path outside the worktree, for which Vite looks
   * below the project's root too: more of it is there than below that root. Asked at once, before
   * the test learns of the import's end and removes its folder.
   */
  #sought(url: string, root: string): AbsolutePath | null {
    const path = fileOfUrl(url);
    if (path === null || this.paths.toRelative(path) !== null) return null;
    return reach(path) > reach(path, root) ? path : null;
  }

  /**
   * After a run, while its instance still holds the module graph: what each
   * file of `completed` that reaches an importer read through it. An import
   * that no file reaches (a setup file's) counts for all of them.
   */
  take(): (completed: readonly TestFileRef[]) => Map<AbsolutePath, ImportReads> {
    const asked: Asked[] = [
      ...this.#looked.map(({ paths, missed, sought, importer, environment }) => ({
        paths,
        missed,
        sought,
        loaded: false,
        above: this.#computed.above(importer, environment),
      })),
      ...this.#computed.take().map(({ files, above }) => ({
        paths: files,
        missed: new Set<AbsolutePath>(),
        sought: null,
        loaded: true,
        above,
      })),
    ];
    this.#looked = [];
    this.#computed.clear();
    return (completed) => {
      const reads = new Map<AbsolutePath, ImportReads>();
      const files = completed.map((file) => this.paths.toAbsolute(file.path));
      for (const { paths, missed, sought, loaded, above } of asked) {
        const reaching = files.filter((file) => above.has(file));
        for (const file of reaching.length > 0 ? reaching : files) {
          const read = reads.get(file) ?? {
            paths: new Set(),
            missed: new Set(),
            sought: new Set<AbsolutePath>(),
            modules: new Set(),
            other: new Set(),
          };
          reads.set(file, read);
          if (sought !== null) read.sought?.add(sought);
          for (const path of paths) {
            (missed.has(path) ? read.missed : read.paths).add(path);
            if (loaded) read.modules.add(path);
            else read.other.add(path);
          }
        }
      }
      return reads;
    };
  }
}

/**
 * Row 032-886: what decides which file `target` stands for. A folder's
 * `package.json`, there or not, and each path that would be found first. A
 * file named in full is what the import means.
 *
 * Also a path that is there (032-957): Vite can have answered from what it
 * keeps for the run, and that file has come since. It counts where its folder
 * really is, as Vite names the served file: nothing below a link is an input.
 */
function deciding(
  target: AbsolutePath,
  served: AbsolutePath | null,
  extensions: readonly string[],
): AbsolutePath[] {
  const manifest = isFolder(target) ? [join(target, "package.json")] : [];
  const names = isFile(target)
    ? [target]
    : [...manifest, ...resolutionCandidates(target, extensions)];
  return names.map(inPlace).filter((path) => path !== served);
}

/**
 * A path that is there, named by where its folder really is. The last part stays:
 * a link that takes the name over is itself what decides.
 */
function inPlace(path: AbsolutePath): AbsolutePath {
  try {
    const folder = realpathSync(dirname(path));
    return existsSync(path) ? join(folder, basename(path)) : path;
  } catch {
    return path; // Its folder is missing, or has just gone.
  }
}

/** The runner made a relative URL absolute. It can start at the disk's root or at the project's. */
function spelled(url: string, root: string): AbsolutePath[] {
  const path = fileOfUrl(url);
  if (path === null) return [];
  return path.startsWith(`${root}/`) ? [path] : [path, join(root, path)];
}

/**
 * `path`, each link on its way, and where it leads, there or not. A test can link to a file of
 * the project from a folder of its own, and remove that folder after (032-1337).
 */
function led(path: AbsolutePath): AbsolutePath[] {
  const names = [path];
  let at: string = "/";
  const rest = path.split("/");
  for (let part = rest.shift(); part !== undefined; part = rest.shift()) {
    const next = join(at, part);
    const target = names.length <= MAX_LINKS ? linkOf(next) : null;
    if (target === null) {
      at = next;
      continue;
    }
    names.push(next);
    if (isAbsolute(target)) at = "/";
    rest.unshift(...target.split("/"));
  }
  return [...names, at];
}

/** As the kernel: more is a circle. */
const MAX_LINKS = 40;

function linkOf(path: string): string | null {
  try {
    return readlinkSync(path);
  } catch {
    return null; // No link, or nothing is there.
  }
}

/** How much of `path` is there below `base`, in characters. */
function reach(path: AbsolutePath, base = ""): number {
  let at: string = path;
  while (at !== "/" && !existsSync(base + at)) at = dirname(at);
  return at.length;
}

const isFile = (path: AbsolutePath) => statSync(path, { throwIfNoEntry: false })?.isFile() === true;
const isFolder = (path: AbsolutePath) =>
  statSync(path, { throwIfNoEntry: false })?.isDirectory() === true;
