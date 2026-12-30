import { existsSync, realpathSync, statSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import type { DevEnvironment } from "vite";
import type { TestProject, Vitest } from "vitest/node";
import type { WorktreePaths } from "../../core/fs/worktree-paths.js";
import type { AbsolutePath } from "../../core/types/common.js";
import type { TestFileRef } from "../../core/types/keys.js";
import { ComputedImports } from "./computed-imports.js";
import { resolutionCandidates } from "./graph.js";
import type { OutsideImports } from "./outside-imports.js";
import { resolveExtensions } from "./project.js";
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
  /** 032-1196. The graph names it too, so it is not computed-only. */
  readonly generated?: boolean;
  /** Every path that would have resolved it or would now, or the one file that is there and did not load. */
  readonly paths: readonly AbsolutePath[];
  /** Of `paths`, those that were not there. */
  readonly missed: ReadonlySet<AbsolutePath>;
  readonly importer: string | undefined;
  readonly environment: DevEnvironment;
}

/** Files that some imports of a run looked for or loaded, and every file above those imports. */
interface Asked {
  readonly paths: Iterable<AbsolutePath>;
  readonly missed: ReadonlySet<AbsolutePath>;
  readonly loaded: boolean;
  readonly generated?: boolean;
  readonly above: ReadonlySet<AbsolutePath>;
}

/** What a test file read through imports that no transform names. */
export interface ImportReads {
  readonly paths: Set<AbsolutePath>;
  /** Looked for and not there (032-957). In `paths` too if another import found it. */
  readonly missed: Set<AbsolutePath>;
  /** Of `paths`, those it loaded. */
  readonly modules: Set<AbsolutePath>;
  /** Reads with evidence independent of the late module walk. */
  readonly other: Set<AbsolutePath>;
  readonly generated?: Set<AbsolutePath>;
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
  /** No proof if two fetches disagreed, even if the last one matches disk. */
  readonly sources = new Map<AbsolutePath, string | undefined>();

  constructor(
    private readonly paths: WorktreePaths,
    private readonly outside: OutsideImports,
    private readonly source?: (env: DevEnvironment, id: string) => string | undefined,
  ) {}

  /** Before each run: a project server can come later. A Vitest without this function is left alone. */
  attach(vitest: Vitest): void {
    this.#looked = [];
    this.sources.clear();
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
      let served: { readonly id?: string };
      try {
        served = (await fetch(url, importer, environment, ...rest)) as typeof served;
      } catch (error) {
        const paths = this.#targets(url, root).flatMap((target) =>
          // A file that is there failed for what it holds.
          isFile(target) ? [target] : resolutionCandidates(target, extensions),
        );
        this.#look(paths, importer, environment);
        throw error;
      }
      this.outside.served(url, served, importer, environment);
      // None for an external module, which Node loads where the recorder sees it, nor for one
      // that the worker holds: this run asked for it before.
      if (importer !== undefined && served.id !== undefined) {
        const computed = this.#computed.note(served.id, importer, environment);
        const file = fileOfUrl(served.id);
        if (file && this.paths.isProjectFile(file)) {
          const hash = this.source?.(environment, served.id);
          const same = !this.sources.has(file) || this.sources.get(file) === hash;
          this.sources.set(file, same ? hash : undefined);
          if (hash && !computed)
            this.#looked.push({
              paths: [file],
              missed: new Set(),
              importer,
              environment,
              generated: true,
            });
        }
        if (!computed) return served;
        const paths = this.#targets(url, root).flatMap((target) =>
          deciding(target, file, extensions),
        );
        this.#look(paths, importer, environment);
      }
      return served;
    };
  }

  /** What is missing is asked now: the run can make it later. */
  #look(
    paths: readonly AbsolutePath[],
    importer: string | undefined,
    environment: DevEnvironment,
  ): void {
    if (paths.length === 0) return;
    const missed = new Set(paths.filter((path) => !existsSync(path)));
    this.#looked.push({ paths, missed, importer, environment });
  }

  /** The runner made a relative URL absolute. It can start at the disk's root or at the project's. */
  #targets(url: string, root: string): AbsolutePath[] {
    const path = fileOfUrl(url);
    if (path === null) return [];
    const named = path.startsWith(`${root}/`) ? [path] : [path, join(root, path)];
    return named.filter((target) => this.paths.isProjectFile(target));
  }

  /**
   * After a run, while its instance still holds the module graph: what each
   * file of `completed` that reaches an importer read through it. An import
   * that no file reaches (a setup file's) counts for all of them.
   */
  take(): (completed: readonly TestFileRef[]) => Map<AbsolutePath, ImportReads> {
    const asked: Asked[] = [
      ...this.#looked.map(({ paths, missed, importer, environment, generated }) => ({
        generated: !!generated,
        paths,
        missed,
        loaded: false,
        above: this.#computed.above(importer, environment),
      })),
      ...this.#computed.take().map(({ files, above }) => ({
        paths: files,
        missed: new Set<AbsolutePath>(),
        loaded: true,
        above,
      })),
    ];
    this.#looked = [];
    this.#computed.clear();
    return (completed) => {
      const reads = new Map<AbsolutePath, ImportReads>();
      const files = completed.map((file) => this.paths.toAbsolute(file.path));
      for (const { paths, missed, loaded, above, generated } of asked) {
        const reaching = files.filter((file) => above.has(file));
        for (const file of reaching.length > 0 ? reaching : files) {
          const read = reads.get(file) ?? {
            paths: new Set(),
            missed: new Set(),
            modules: new Set(),
            other: new Set(),
            generated: new Set(),
          };
          reads.set(file, read);
          for (const path of paths) {
            (missed.has(path) ? read.missed : read.paths).add(path);
            if (generated) read.generated?.add(path);
            else if (loaded) read.modules.add(path);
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

const isFile = (path: AbsolutePath) => statSync(path, { throwIfNoEntry: false })?.isFile() === true;
const isFolder = (path: AbsolutePath) =>
  statSync(path, { throwIfNoEntry: false })?.isDirectory() === true;
