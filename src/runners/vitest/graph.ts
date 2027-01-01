import { existsSync, statSync } from "node:fs";
import { builtinModules } from "node:module";
import { basename, dirname, extname, isAbsolute, join, posix, relative, resolve } from "node:path";
import type { Alias, DevEnvironment } from "vite";
import type { TestProject } from "vitest/node";
import { compare } from "../../core/fs/compare.js";
import type { WorktreePaths } from "../../core/fs/worktree-paths.js";
import type { AbsolutePath, RelativePath } from "../../core/types/common.js";
import type { FileImports } from "../../core/types/runner.js";
import { environmentPackage, moduleLoads } from "./loads.js";

/** Files reached from some entry files through the transform graph. */
export interface ImportClosure {
  /** Existing files, entries included. May contain `node_modules` and paths outside the root. */
  readonly files: ReadonlySet<AbsolutePath>;
  /**
   * Import targets that do not exist on disk: deleted files, and unresolved
   * relative specifiers resolved against their importer (extension as
   * written, possibly none).
   */
  readonly missing: ReadonlySet<AbsolutePath>;
  /**
   * Package specifiers Vite left as written, by importing file: a package it
   * did not resolve. Task 001-105: keyed as Node would look them up. A
   * package name, or `<name>/package.json` for a read of its manifest
   * (review wave-11d S1).
   */
  readonly bare: ReadonlyMap<AbsolutePath, ReadonlySet<string>>;
  /** Node builtins the walked files import, without `node:` or a subpath. */
  readonly builtins: ReadonlySet<string>;
  /**
   * Packages looked up from the project root, `root`: the environment an
   * entry's docblock names (review wave-11b B1). Vitest reads the docblock of
   * a test file only.
   */
  readonly rooted: ReadonlySet<string>;
  readonly root: AbsolutePath;
  /**
   * Row 032-1244: an import led nowhere, and these lists do not say so
   * (`isUntold`). `importClosure` gives it; a one-hop read does not.
   */
  readonly untold?: boolean;
  /**
   * Spec 015 D11: each walked file outside `node_modules` with a transform,
   * and its targets. `importClosure` gives them; a one-hop read does not.
   */
  readonly edges?: ReadonlyMap<AbsolutePath, ImportEdges>;
}

/** One file's import targets as its transform gave them, static apart from dynamic (spec 015 D11). */
export interface ImportEdges {
  /** `import`, `export ... from` and a relative `require` resolved here. */
  readonly static: readonly AbsolutePath[];
  /** `import()` with a literal specifier. */
  readonly dynamic: readonly AbsolutePath[];
}

/** One hop of the transform graph out of a project file. */
interface ImportTargets {
  readonly targets: readonly AbsolutePath[];
  readonly bare: readonly string[];
  readonly builtins: readonly string[];
  readonly untold: boolean;
  /** The package of the environment the file's docblock names. */
  readonly environment: string | null;
  /** IDs of the virtual modules it imports statically. */
  readonly virtual: readonly string[];
  /** `targets` by kind; `null` when the file has no transform, so its imports are unknown. */
  readonly edges: ImportEdges | null;
}

/**
 * What a module's transform says of its imports, and nothing of what the disk
 * says: that is `targetsNow`'s part, for each walk anew (row 032-1379).
 */
export interface ModuleImports {
  readonly file: AbsolutePath;
  /** What Vite made of the file, which the rest was read from; `null` when it has none. */
  readonly transform: Transformed | null;
  /** The hop, if each file that an import names is there. */
  readonly hop: ImportTargets;
  /** The files it names whose URL names one in the public folder when they are not there. */
  readonly served: ReadonlyMap<AbsolutePath, AbsolutePath>;
  /** The `require` calls, when one of them names a file. Else the hop has them. */
  readonly requires: readonly string[];
}

/** One hop out of a project file. A walk takes its own, or what a walk beside it read. */
export type ImportsOf = (project: TestProject, file: AbsolutePath) => Promise<ModuleImports>;

const BUILTINS: ReadonlySet<string> = new Set(
  builtinModules.map((name) => name.split("/")[0] ?? name),
);

/**
 * Transitive static and dynamic imports of `entries` in the project's `ssr`
 * environment. Transforms, never executes; reuses cached transforms.
 *
 * Mirrors Vitest's own `getAffectedModules` walk (research vitest-internals
 * Q2) with two differences: missing targets are kept, because Vitest's walk
 * drops the edge to a deleted file and loses its importers, and a file that
 * fails to transform ends the walk on that branch instead of rejecting.
 *
 * Row 032-771: the walk goes on through the static imports of a virtual
 * module, which name no file of their own: what takes one over is in no recorded
 * read. Its dynamic imports are left to `virtualReads`: a module of generated
 * routes would bring the whole project into each test that reaches it.
 *
 * Row 032-1379: `importsOf` shares what walks beside this one read (`TurnImports`).
 */
export async function importClosure(
  project: TestProject,
  entries: readonly AbsolutePath[],
  importsOf: ImportsOf = moduleImports,
): Promise<ImportClosure> {
  const disk = new AskedOnce();
  const closure = await walkImports(project, entries, importsOf, disk.there);
  return disk.lost() ? walkImports(project, entries, importsOf, existsSync) : closure;
}

async function walkImports(
  project: TestProject,
  entries: readonly AbsolutePath[],
  importsOf: ImportsOf,
  there: (file: AbsolutePath) => boolean,
): Promise<ImportClosure> {
  const files = new Set<AbsolutePath>();
  const missing = new Set<AbsolutePath>();
  const bare = new Map<AbsolutePath, ReadonlySet<string>>();
  const builtins = new Set<string>();
  const rooted = new Set<string>();
  const edges = new Map<AbsolutePath, ImportEdges>();
  const entrySet = new Set(entries);
  const virtual = new Set<string>();
  let untold = false;

  const through = async (id: string): Promise<void> => {
    if (virtual.has(id)) return;
    virtual.add(id);
    const code = await transformOf(project, id);
    if (code === null) return;
    const deps = (code.deps ?? []).map((dep) => [dep, depPaths(dep, id, project)] as const);
    // The packages and builtins of a virtual module are in no list.
    untold ||= deps.some(([dep, paths]) => isUntold(dep, paths.length > 0, aliasesOf(project)));
    const files = deps.flatMap(([, paths]) => paths);
    await Promise.all([...files.map(visit), ...virtualDeps(code).map(through)]);
  };
  const visit = async (file: AbsolutePath): Promise<void> => {
    if (files.has(file) || missing.has(file)) return;
    if (!there(file)) {
      missing.add(file);
      return;
    }
    files.add(file);
    if (file.includes("node_modules")) return;
    const hop = targetsNow(await importsOf(project, file), there);
    if (hop.bare.length > 0) bare.set(file, new Set(hop.bare));
    for (const name of hop.builtins) builtins.add(name);
    untold ||= hop.untold;
    if (hop.environment !== null && entrySet.has(file)) rooted.add(hop.environment);
    if (hop.edges !== null) edges.set(file, hop.edges);
    await Promise.all([...hop.targets.map(visit), ...hop.virtual.map(through)]);
  };

  await Promise.all(entries.map(visit));
  return { files, missing, bare, builtins, rooted, root: project.config.root, untold, edges };
}

/**
 * What `file` imports in one hop, statically or dynamically: existing files
 * and missing targets, as `importClosure` reports them, without `file`.
 * Spec 001 D5 step 4: "test files that import a changed path directly
 * according to the runner's module graph".
 */
export async function directImports(
  project: TestProject,
  file: AbsolutePath,
): Promise<ImportClosure> {
  const files = new Set<AbsolutePath>();
  const missing = new Set<AbsolutePath>();
  const hop = targetsNow(await moduleImports(project, file), existsSync);
  for (const target of hop.targets) {
    (existsSync(target) ? files : missing).add(target);
  }
  const bare = new Map(hop.bare.length > 0 ? [[file, new Set(hop.bare)]] : []);
  const rooted = new Set(hop.environment === null ? [] : [hop.environment]);
  return {
    files,
    missing,
    bare,
    builtins: new Set(hop.builtins),
    rooted,
    root: project.config.root,
  };
}

type Transformed = NonNullable<Awaited<ReturnType<DevEnvironment["transformRequest"]>>>;

/** The transform of a file or a virtual module, cached or made now; `null` when it has none. */
async function transformOf(project: TestProject, id: string): Promise<Transformed | null> {
  const environment = project.vite.environments.ssr;
  if (!environment) {
    throw new Error(`vitest adapter: project "${project.name}" has no ssr environment`);
  }
  try {
    const known = environment.moduleGraph.getModuleById(id);
    return (
      known?.transformResult ??
      (await environment.transformRequest(known?.url ?? (await urlOf(environment, id))))
    );
  } catch {
    // A syntax error: the file stays in the closure and its run reports
    // the error as a file-level error. Its imports are unknown until fixed.
    return null;
  }
}

/** The transform of `file` that Vite would give again as it is. */
export function servedTransform(project: TestProject, file: AbsolutePath): Transformed | null {
  const graph = project.vite.environments.ssr?.moduleGraph;
  return graph?.getModuleById(file)?.transformResult ?? null;
}

/** What an existing project file imports, by its transform alone. */
export async function moduleImports(
  project: TestProject,
  file: AbsolutePath,
): Promise<ModuleImports> {
  const transform = await transformOf(project, file);
  if (transform === null) {
    return { file, transform, hop: NO_TARGETS, served: new Map(), requires: [] };
  }
  const targets: AbsolutePath[] = [];
  const edges = { static: [] as AbsolutePath[], dynamic: [] as AbsolutePath[] };
  const bare: string[] = [];
  const builtins: string[] = [];
  const served = new Map<AbsolutePath, AbsolutePath>();
  // Kept apart before they are joined: Vite lists a literal `import()` only in `dynamicDeps`.
  const deps = [
    ...(transform.deps ?? []).map((dep) => [dep, edges.static] as const),
    ...(transform.dynamicDeps ?? []).map((dep) => [dep, edges.dynamic] as const),
  ];
  let untold = false;
  for (const [dep, kind] of deps) {
    const path = depToPath(dep, file, project.config.root);
    const told = path !== null || addName(dep, bare, builtins);
    untold ||= isUntold(dep, told, aliasesOf(project));
    if (path === null) continue;
    targets.push(path);
    kind.push(path);
    const inPublic = publicTwin(dep, path, project);
    if (inPublic !== null) served.set(path, inPublic);
  }
  const loads = moduleLoads(file, transform);
  const named = loads.environment === null ? null : environmentPackage(loads.environment);
  const hop = {
    targets,
    bare,
    builtins,
    untold,
    environment: named,
    virtual: virtualDeps(transform),
    edges,
  };
  const asksDisk = loads.requires.some(isRelative);
  if (!asksDisk) addRequires(file, loads.requires, hop);
  if (loads.unnamed) builtins.push("module");
  return { file, transform, hop, served, requires: asksDisk ? loads.requires : [] };
}

/**
 * Whether a file is there, asked once in a walk: many modules import the same one,
 * and the disk took more than half of a walk's time (row 032-1379). One walk only.
 */
class AskedOnce {
  readonly #known = new Map<AbsolutePath, boolean>();

  readonly there = (file: AbsolutePath): boolean => {
    let there = this.#known.get(file);
    if (there === undefined) {
      there = existsSync(file);
      this.#known.set(file, there);
    }
    return there;
  };

  /**
   * Whether a file that was found has gone. A later import of its path may have read
   * the file of that name in the public folder, which this walk does not name. So the
   * walk is made again. One that came instead is named already, as missing.
   */
  lost(): boolean {
    for (const [file, there] of this.#known) if (there && !existsSync(file)) return true;
    return false;
  }
}

/** Whether a list has the name of `specifier` now. */
function addName(specifier: string, bare: string[], builtins: string[]): boolean {
  const builtin = builtinOf(specifier);
  if (builtin !== null) builtins.push(builtin);
  else {
    const name = packageName(specifier);
    if (name === null) return false;
    bare.push(isManifest(specifier, name) ? specifier : name);
  }
  return true;
}

/**
 * The hop as the disk is now. A walk never takes this answer from another one: a
 * file can come, go or stand before another while the walks go on, and the key
 * would not name what it brings (row 032-1379).
 */
function targetsNow(
  { file, hop, served, requires }: ModuleImports,
  there: (file: AbsolutePath) => boolean,
): ImportTargets {
  const gone = new Set([...served.keys()].filter((path) => !there(path)));
  if (gone.size === 0 && requires.length === 0) return hop;
  const withPublic = (files: readonly AbsolutePath[]) =>
    files.flatMap((path) => {
      const inPublic = gone.has(path) ? served.get(path) : undefined;
      return inPublic === undefined ? [path] : [path, inPublic];
    });
  const now = {
    ...hop,
    targets: withPublic(hop.targets),
    bare: [...hop.bare],
    builtins: [...hop.builtins],
    edges: {
      static: withPublic(hop.edges?.static ?? []),
      dynamic: withPublic(hop.edges?.dynamic ?? []),
    },
  };
  addRequires(file, requires, now);
  return now;
}

/**
 * Review wave-11b B2: a `require` Vite does not see. One no specifier
 * names can reach any package, as `module` can. Review wave-11d S3: a
 * relative one reaches a file, walked like an import's.
 */
function addRequires(
  file: AbsolutePath,
  requires: readonly string[],
  hop: {
    targets: AbsolutePath[];
    bare: string[];
    builtins: string[];
    edges: { static: AbsolutePath[] };
  },
): void {
  const fromDeps = hop.targets.length;
  for (const specifier of requires) {
    if (isRelative(specifier)) {
      const target = requireTarget(file, specifier);
      if (target === null) hop.builtins.push("module");
      else hop.targets.push(target);
      const manifest = folderManifest(file, specifier, target);
      if (manifest !== null) hop.targets.push(manifest);
    } else if (!addName(specifier, hop.bare, hop.builtins)) {
      // An absolute path or a `#` import, not resolved here: it can load anything.
      hop.builtins.push("module");
    }
  }
  // A relative `require` resolved here loads its target as an import does.
  hop.edges.static.push(...hop.targets.slice(fromDeps));
}

/**
 * Row 032-788: the URL that a Vitest worker asks for a file by, as Vitest makes
 * it (`normalizeResolvedIdToUrl`, a copy of Vite's). A module keeps the URL of
 * its first request. Asked for by its path before the run, a setup file had
 * another one than the worker looks for: with `isolate: false` it was then not
 * evaluated again for the next test file, whose hooks were missing.
 */
async function urlOf(environment: DevEnvironment, file: string): Promise<string> {
  const resolved = await environment.pluginContainer.resolveId(file);
  if (!resolved || resolved.external) return file;
  const { id } = resolved;
  const root = environment.config.root.replace(/\/?$/, "/");
  if (id.startsWith(root)) return id.slice(root.length - 1);
  return isAbsolute(id) && existsSync(id.replace(/[?#].*$/, "")) ? posix.join("/@fs/", id) : file;
}

const NO_TARGETS: ImportTargets = {
  targets: [],
  bare: [],
  builtins: [],
  untold: false,
  environment: null,
  virtual: [],
  edges: null,
};

/**
 * Spec 015 D11: `closure`'s edges as the runner reports them, each walked
 * project file with the sha1 of the bytes its transform read (`readHash`)
 * and its project targets, sorted. A file without a stamp of its read is
 * left out: its bytes are not known. `shared` keeps one entry per file, so
 * closures that walked a file at the same bytes to the same targets hold
 * one copy; a closure here averages some 300 files.
 *
 * Row 011-414: an entry is a function of the file, its sha1, its absolute
 * targets and `paths`. A file walked again with all four as `shared`'s entry
 * was made from takes that entry without converting its targets again.
 */
export function fileImports(
  closure: ImportClosure,
  paths: WorktreePaths,
  readHash: (file: AbsolutePath) => string | undefined,
  shared: Map<AbsolutePath, FileImports>,
): FileImports[] {
  const relative = (files: readonly AbsolutePath[]): RelativePath[] => [
    ...new Set(files.flatMap((f) => (paths.isProjectFile(f) ? (paths.toRelative(f) ?? []) : []))),
  ];
  const out: FileImports[] = [];
  for (const [file, edges] of closure.edges ?? []) {
    const sha1 = readHash(file);
    if (sha1 === undefined) continue;
    const held = shared.get(file);
    if (held !== undefined && held.sha1 === sha1 && sameWalk(MADE_FROM.get(held), paths, edges)) {
      out.push(held);
      continue;
    }
    const path = paths.isProjectFile(file) ? paths.toRelative(file) : null;
    if (path === null) continue;
    const entry = {
      path,
      sha1,
      static: relative(edges.static).sort(compare),
      dynamic: relative(edges.dynamic).sort(compare),
    };
    const same = held !== undefined && sameImports(held, entry);
    const kept = same ? held : entry;
    out.push(kept);
    if (!same) shared.set(file, entry);
    MADE_FROM.set(kept, { paths, edges });
  }
  return out;
}

/** Row 011-414: the walk each `fileImports` entry was last converted from. */
const MADE_FROM = new WeakMap<FileImports, { paths: WorktreePaths; edges: ImportEdges }>();

function sameWalk(
  made: { paths: WorktreePaths; edges: ImportEdges } | undefined,
  paths: WorktreePaths,
  edges: ImportEdges,
): boolean {
  return (
    made !== undefined &&
    made.paths === paths &&
    sameList(made.edges.static, edges.static) &&
    sameList(made.edges.dynamic, edges.dynamic)
  );
}

function sameList(x: readonly string[], y: readonly string[]): boolean {
  return x.length === y.length && x.every((value, i) => value === y[i]);
}

function sameImports(a: FileImports, b: FileImports): boolean {
  return a.sha1 === b.sha1 && sameList(a.static, b.static) && sameList(a.dynamic, b.dynamic);
}

/** Whether `specifier` reads the manifest of package `name`, and so loads none of its code. */
function isManifest(specifier: string, name: string): boolean {
  return (specifier.split("?")[0] ?? specifier) === `${name}/package.json`;
}

function isRelative(specifier: string): boolean {
  return (
    specifier.startsWith("./") ||
    specifier.startsWith("../") ||
    specifier === "." ||
    specifier === ".."
  );
}

/** The extensions Node's `require` tries, in its order. */
const REQUIRE_EXTENSIONS = [".js", ".json", ".node"];

/**
 * The file a relative `require` from `importer` loads, as Node resolves it:
 * the path, the path with each extension, then the `index` of a directory.
 * A path where nothing exists is returned as is, a missing target whose
 * resolution candidates the closure holds. `null` for a directory with a
 * `package.json`, whose `main` is not resolved here, or with no `index`
 * (review wave-11d S3).
 */
function requireTarget(importer: AbsolutePath, specifier: string): AbsolutePath | null {
  const path = resolve(dirname(importer), specifier);
  const kind = (candidate: string) => statSync(candidate, { throwIfNoEntry: false });
  if (kind(path)?.isFile()) return path;
  for (const ext of REQUIRE_EXTENSIONS) if (kind(`${path}${ext}`)?.isFile()) return `${path}${ext}`;
  if (!kind(path)?.isDirectory()) return path;
  if (existsSync(join(path, "package.json"))) return null;
  for (const ext of REQUIRE_EXTENSIONS) {
    const index = join(path, `index${ext}`);
    if (kind(index)?.isFile()) return index;
  }
  return null;
}

/**
 * Row 032-882: the `package.json` of the folder a relative `require` names, there
 * or not: it says which file is loaded. `null` when `target` is a path of that name.
 */
function folderManifest(
  importer: AbsolutePath,
  specifier: string,
  target: AbsolutePath | null,
): AbsolutePath | null {
  const path = resolve(dirname(importer), specifier);
  return target === null || dirname(target) === path ? join(path, "package.json") : null;
}

/** The builtin a specifier names (`node:fs/promises`, `fs`), without `node:` or a subpath. */
export function builtinOf(specifier: string): string | null {
  const path = specifier.split("?")[0] ?? specifier;
  if (path.startsWith("node:")) return path.slice("node:".length).split("/")[0] ?? null;
  const first = path.split("/")[0] ?? path;
  return BUILTINS.has(first) && !path.includes(":") ? first : null;
}

/** The package a bare specifier names (`@s/p/sub` is `@s/p`), or `null` for anything else. */
export function packageName(specifier: string): string | null {
  const path = specifier.split("?")[0] ?? specifier;
  if (path === "" || /^[./\\\0#]/.test(path) || path.includes(":")) return null;
  const match = /^(?:@[^/]+\/)?[^/]+/.exec(path);
  return match?.[0] ?? null;
}

const aliasesOf = (project: TestProject): readonly Alias[] => project.vite.config.resolve.alias;

/**
 * Whether a transform dependency led nowhere and the walk does not say so (row
 * 032-1244): it can lead to a file in another worktree. Vite leaves such a name as
 * written; one that it found has its URL, or `/@id/` before a virtual module's ID.
 * `told`: a path, a package or a builtin of the walk stands for it.
 *
 * An alias can have led any name, also one that reads as an address or as a file
 * beside the importer. Without one these lead where they say, as `/@` names do.
 */
export function isUntold(dep: string, told: boolean, aliases: readonly Alias[]): boolean {
  if (told && !isRelative(dep)) return false;
  // As Vite's alias plugin compares them.
  const leads = ({ find }: Alias): boolean =>
    typeof find === "string" ? dep === find || dep.startsWith(`${find}/`) : dep.search(find) >= 0;
  if (aliases.some(leads)) return true;
  return !told && builtinOf(dep) === null && !/^(?:\/@|\0|data:|https?:)/.test(dep);
}

/** A transform dependency as a filesystem path, or `null` for virtual and bare ids. */
export function depToPath(dep: string, importer: string, root: AbsolutePath): AbsolutePath | null {
  if (dep.startsWith("\0") || dep.includes(":")) return null;
  // Review wave 7, N1: `?raw`, `?url` and the like name the same file.
  const path = dep.split("?")[0] ?? dep;
  if (path.startsWith("/@fs/")) return path.slice("/@fs".length);
  if (path.startsWith("/@")) return null;
  if (path.startsWith("/")) return join(root, path);
  // Vite keeps a relative specifier it could not resolve (target missing).
  if (!isAbsolute(importer)) return null;
  if (path.startsWith("./") || path.startsWith("../")) return resolve(dirname(importer), path);
  return null;
}

/**
 * Row 032-883: the paths a transform dependency can stand for. Vite leaves the
 * URL of a file in the public folder as it is, so one that names nothing in the
 * root names that file too, there or not.
 */
function depPaths(dep: string, importer: string, project: TestProject): AbsolutePath[] {
  const { root } = project.config;
  const path = depToPath(dep, importer, root);
  if (path === null) return [];
  const inPublic = publicTwin(dep, path, project);
  return inPublic === null || existsSync(path) ? [path] : [path, inPublic];
}

/** The file in the public folder that `dep` names if there is none at `path`. */
function publicTwin(dep: string, path: AbsolutePath, project: TestProject): AbsolutePath | null {
  const { publicDir } = project.vite.config;
  if (!publicDir || !/^\/(?!@)/.test(dep)) return null;
  return join(publicDir, relative(project.config.root, path));
}

/** The IDs of the virtual modules that `code` imports statically, as Vite's `unwrapId` reads them. */
const virtualDeps = (code: Transformed): string[] =>
  (code.deps ?? [])
    .filter((dep) => dep.startsWith("/@id/"))
    .map((dep) => dep.slice("/@id/".length).replace("__x00__", "\0"));

/** Vite resolves a JavaScript specifier to its TypeScript twin when the importer is TypeScript. */
const TYPESCRIPT_TWINS: Readonly<Record<string, readonly string[]>> = {
  ".js": [".ts", ".tsx"],
  ".jsx": [".tsx"],
  ".mjs": [".mts"],
  ".cjs": [".cts"],
};

/**
 * Every path whose appearance could resolve a missing import target: the
 * target itself, the target with each extension, `index` with each extension
 * inside it, and the TypeScript twin of a JavaScript extension.
 *
 * Spec 001 D3: the closure has "for every unresolved import the target path
 * and its resolution candidates (each configured extension and `index`
 * file)". A candidate that never appears only costs a longer closure; a
 * missing candidate lets a result be inherited where the import resolves.
 */
export function resolutionCandidates(
  target: AbsolutePath,
  extensions: readonly string[],
): AbsolutePath[] {
  const ext = extname(target);
  const twins = (TYPESCRIPT_TWINS[ext] ?? []).map((twin) => target.slice(0, -ext.length) + twin);
  return [
    target,
    ...extensions.map((e) => `${target}${e}`),
    ...extensions.map((e) => join(target, `index${e}`)),
    ...twins,
  ];
}

/**
 * Every resolution candidate of the closure's missing targets (D3). Test file
 * closures and the environment's setup closures list them, so an add that
 * resolves one re-keys what imports it.
 */
export function missingCandidates(
  closure: ImportClosure,
  extensions: readonly string[],
): Set<AbsolutePath> {
  const candidates = new Set<AbsolutePath>();
  for (const target of closure.missing) {
    for (const candidate of resolutionCandidates(target, extensions)) candidates.add(candidate);
  }
  return candidates;
}

/**
 * The inverse of `resolutionCandidates`: every import target that has `path`
 * among its candidates. An import of one of these targets may resolve to
 * `path` once it exists, whether it was unresolved or resolved to another
 * candidate before. A configured extension can have several parts, so
 * `foo.web.js` can be meant by `./foo` and by `./foo.web` (row 032-700).
 */
export function resolutionBases(path: AbsolutePath, extensions: readonly string[]): AbsolutePath[] {
  const ext = extname(path);
  const bases = [path];
  if (ext === "") return bases;
  const name = basename(path);
  for (const e of new Set(extensions)) {
    if (e === "" || e === name || !name.endsWith(e)) continue;
    bases.push(path.slice(0, -e.length));
    if (name === `index${e}`) bases.push(dirname(path));
  }
  for (const [js, twins] of Object.entries(TYPESCRIPT_TWINS)) {
    if (twins.includes(ext)) bases.push(path.slice(0, -ext.length) + js);
  }
  return bases;
}

/** True when `path` is a missing import target, allowing for a specifier written without extension. */
export function isMissingTarget(
  closure: ImportClosure,
  path: AbsolutePath,
  extensions: readonly string[],
): boolean {
  const ext = extname(path);
  if (ext !== "" && closure.missing.has(path.slice(0, -ext.length))) return true;
  return resolutionBases(path, extensions).some((base) => closure.missing.has(base));
}
