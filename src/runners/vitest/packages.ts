import { readdirSync, realpathSync, statSync } from "node:fs";
import { readFile } from "node:fs/promises";
import { dirname, isAbsolute, join } from "node:path";
import { init, parse } from "es-module-lexer";
import type { TestProject } from "vitest/node";
import { compare } from "../../core/fs/compare.js";
import type { WorktreePaths } from "../../core/fs/worktree-paths.js";
import type { AbsolutePath, RelativePath } from "../../core/types/common.js";
import type { PackageImport, RunnerPackages } from "../../core/types/runner.js";
import { builtinOf, type ImportClosure, packageName } from "./graph.js";
import { environmentPackage, sourceLoads } from "./loads.js";
import type { ProjectInputs } from "./project.js";

const NODE_MODULES = "node_modules/";

/**
 * The builtin a closure reports for a load no package name stands for: a
 * file under `node_modules` outside any package (`.vite/deps_ssr`, Vite's
 * pre-bundled packages; review wave-11b N4), or a `require` no specifier
 * names. Like `module` itself, it can reach any package.
 */
const UNNAMED = "module";

/**
 * The installed packages and builtins a closure's project files import in
 * one hop (spec 001 D3, task 001-105). A package entry Vite resolved,
 * `<dir>/node_modules/<name>/...`, is looked up from `<dir>`; a specifier
 * Vite left bare from its importer's directory; the environment a docblock
 * names from the project root (task 001-109). Entries outside the worktree
 * are left out: no install of this worktree holds them, so its keys could
 * not cover them either way. Vite names a file by its real path, so one behind
 * a `node_modules` that is a link, or behind a package that is one, is taken
 * back to that link first (032-603, 032-613).
 */
export function closurePackages(graph: ImportClosure, paths: WorktreePaths): RunnerPackages {
  const imports: PackageImport[] = [];
  const builtins = new Set(graph.builtins);
  const unlink = linkedModules([graph.root, ...graph.files], paths);
  for (const file of graph.files) {
    const entry = installedEntry(unlink(file), paths);
    if (entry === "unnamed") builtins.add(UNNAMED);
    else if (entry !== null) imports.push(entry);
  }
  for (const [importer, specifiers] of graph.bare) {
    const from = directoryOf(dirname(importer), paths);
    if (from === null) continue;
    for (const specifier of specifiers) {
      const entry = bareImport(from, specifier);
      if (entry !== null) imports.push(entry);
    }
  }
  const root = directoryOf(graph.root, paths);
  if (root !== null) for (const name of graph.rooted) imports.push({ from: root, name });
  return { imports, builtins: [...builtins].sort(compare) };
}

/**
 * Turns the real path of a file outside the worktree into its path through the
 * link that led there: a `node_modules` beside or above `starts`, or a package
 * in one. Other paths stay as they are. The links are read when the first such
 * file asks.
 */
function linkedModules(
  starts: Iterable<AbsolutePath>,
  paths: WorktreePaths,
): (file: AbsolutePath) => AbsolutePath {
  let links: Link[] | undefined;
  return (file) => {
    if (file === paths.root || paths.toRelative(file) !== null) return file;
    links ??= readLinks(starts, paths).filter(
      ([real]) => real !== paths.root && !paths.toRelative(real),
    );
    for (const [real, link] of links) {
      if (file.startsWith(`${real}/`)) return link + file.slice(real.length);
    }
    return file;
  };
}

type Link = readonly [real: string, link: string];

/** The innermost folder first, as one linked folder can be in another. */
function readLinks(starts: Iterable<AbsolutePath>, paths: WorktreePaths): Link[] {
  const dirs = new Set<string>([paths.root]);
  for (const start of starts) {
    if (!paths.isProjectFile(start)) continue;
    for (let dir: string = start; !dirs.has(dir); dir = dirname(dir)) dirs.add(dir);
  }
  const links: Link[] = [];
  for (const dir of dirs) {
    const modules = join(dir, "node_modules");
    const real = realPath(modules);
    if (real === null) continue;
    if (real !== modules) links.push([real, modules]);
    const { packages, scopes } = linksIn(modules);
    links.push(...packages, ...scopes.flatMap((scope) => linksIn(scope).packages));
  }
  return links.sort(([a], [b]) => b.length - a.length);
}

/** Vite resolves a linked package to its real path, even inside this worktree.
 * Do not certify such a module, or a link or unresolved path, as guest output. */
export function plainModules(starts: Iterable<AbsolutePath>, paths: WorktreePaths) {
  let links: Link[] | undefined;
  return (file: AbsolutePath): boolean => {
    links ??= readLinks(starts, paths);
    return (
      paths.isProjectFile(file) &&
      realPath(file) === file &&
      statSync(file, { throwIfNoEntry: false })?.isFile() === true &&
      !links.some(([real]) => file.startsWith(`${real}/`))
    );
  };
}

interface PackageLinks {
  readonly packages: readonly Link[];
  readonly scopes: readonly string[];
}

/**
 * What {@link linksIn} read, by folder: every test file asks for the same few.
 * An added, removed or replaced link moves the folder's change time.
 */
const known = new Map<string, PackageLinks & { readonly changed: bigint }>();
const KNOWN_LIMIT = 1_000;

/** The packages in one folder that are links, by their real paths, and the `@scope` folders. */
function linksIn(dir: string): PackageLinks {
  const changed = statSync(dir, { bigint: true }).ctimeNs;
  const last = known.get(dir);
  if (last?.changed === changed) return last;
  const packages: Link[] = [];
  const scopes: string[] = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name);
    if (entry.isDirectory() && entry.name.startsWith("@")) scopes.push(path);
    if (!entry.isSymbolicLink()) continue;
    const real = realPath(path);
    // pnpm links each package into its own store.
    if (real !== null && !real.includes(`/${NODE_MODULES}.pnpm/`)) packages.push([real, path]);
  }
  if (known.size >= KNOWN_LIMIT) known.clear();
  known.set(dir, { packages, scopes, changed });
  return { packages, scopes };
}

/** `null` for a link to nothing, and where nothing is. */
function realPath(path: string): string | null {
  try {
    return realpathSync(path);
  } catch {
    return null;
  }
}

/**
 * The package an installed file belongs to, looked up from the directory
 * holding its `node_modules`; `"unnamed"` for a file under `node_modules` in
 * no package; `null` for a project file or one outside the worktree.
 */
function installedEntry(
  file: AbsolutePath,
  paths: WorktreePaths,
): PackageImport | "unnamed" | null {
  const rel = paths.toRelative(file);
  const at = rel === null ? -1 : rel.lastIndexOf(NODE_MODULES);
  if (rel === null || at === -1 || (at > 0 && rel[at - 1] !== "/")) return null;
  const rest = rel.slice(at + NODE_MODULES.length);
  const name = packageName(rest);
  if (name === null) return "unnamed";
  const from = rel.slice(0, Math.max(0, at - 1));
  return rest === `${name}/package.json` ? { from, name, manifest: true } : { from, name };
}

/**
 * The package a bare specifier names, looked up from `from`; a read of its
 * own `package.json` is marked, since it loads no code (review wave-11b N2,
 * wave-11d S1: also through a `require`).
 */
function bareImport(from: RelativePath, specifier: string): PackageImport | null {
  const name = packageName(specifier);
  if (name === null) return null;
  const path = specifier.split("?")[0] ?? specifier;
  return path === `${name}/package.json` ? { from, name, manifest: true } : { from, name };
}

/**
 * Packages every test file of the project can load (D3, task 001-105): the
 * runner itself, looked up from the project root, what the setup and
 * `globalSetup` closures import, and the bare imports and literal
 * `require`s of the config files, which name the config's plugins. Task
 * 001-109 (review wave-11b B1): also what the resolved config names by
 * string, which Vitest loads for every test file of the project.
 */
export async function environmentPackages(
  project: TestProject,
  inputs: ProjectInputs,
  paths: WorktreePaths,
): Promise<RunnerPackages> {
  const setup = closurePackages(inputs.setup, paths);
  const globalSetup = closurePackages(inputs.globalSetup, paths);
  const imports = [...setup.imports, ...globalSetup.imports];
  const builtins = new Set([...setup.builtins, ...globalSetup.builtins]);
  const root = directoryOf(project.config.root, paths);
  // The runner and the config file's imports (its plugins) drive the run in
  // Vitest's own process; no test file imports them (task 001-109, B3).
  const runner: PackageImport[] = root === null ? [] : [{ from: root, name: "vitest" }];
  imports.push(...runner);
  if (root !== null) {
    for (const name of namedByConfig(project.config)) imports.push({ from: root, name });
  }
  const unlink = linkedModules([project.config.root], paths);
  for (const file of configModules(project.config)) {
    const entry = installedEntry(unlink(file), paths);
    if (entry === "unnamed") builtins.add(UNNAMED);
    else if (entry !== null) imports.push(entry);
  }
  await init;
  for (const file of inputs.configFiles) {
    const from = paths.isProjectFile(file) ? directoryOf(dirname(file), paths) : null;
    if (from === null) continue;
    const { specifiers, unnamed } = await loadsOf(file);
    if (unnamed) builtins.add(UNNAMED);
    for (const specifier of specifiers) {
      const builtin = builtinOf(specifier);
      const entry = builtin === null ? bareImport(from, specifier) : null;
      if (builtin !== null) builtins.add(builtin);
      else if (entry !== null) {
        imports.push(entry);
        runner.push(entry);
      }
    }
  }
  return { imports, builtins: [...builtins].sort(compare), runner };
}

/**
 * The reporter names Vitest maps to its own classes before it looks for a
 * package (`ReportersMap`). Its default reporter follows the launching agent
 * and CI (`minimal` or `default`, plus `github-actions`), so reading these as
 * package names keyed the harness (task 001-260).
 */
export const BUILTIN_REPORTERS: ReadonlySet<string> = new Set([
  "default",
  "agent",
  "minimal",
  "blob",
  "verbose",
  "dot",
  "json",
  "tap",
  "tap-flat",
  "junit",
  "tree",
  "hanging-process",
  "github-actions",
]);

/** The resolved config's fields Vitest loads by package name. */
interface NamingConfig {
  readonly environment?: unknown;
  readonly reporters?: unknown;
}

/**
 * Package names the resolved config gives as strings, looked up from the
 * project root: the environment's package and every reporter that is a bare
 * specifier other than a builtin reporter's name, which Vitest never loads
 * as a package (`BUILTIN_REPORTERS`).
 */
function namedByConfig(config: NamingConfig): string[] {
  const names: string[] = [];
  if (typeof config.environment === "string") {
    const name = environmentPackage(config.environment);
    if (name !== null) names.push(name);
  }
  const reporters = Array.isArray(config.reporters) ? config.reporters : [];
  for (const reporter of reporters) {
    const specifier = Array.isArray(reporter) ? reporter[0] : reporter;
    if (typeof specifier !== "string" || BUILTIN_REPORTERS.has(specifier)) continue;
    const name = packageName(specifier);
    if (name !== null) names.push(name);
  }
  return names;
}

/** The resolved config's fields Vitest resolves to the paths of modules it loads. */
interface ModuleConfig {
  readonly snapshotSerializers?: unknown;
  readonly runner?: unknown;
  readonly snapshotEnvironment?: unknown;
  readonly diff?: unknown;
}

/**
 * The modules the resolved config names by path. Vitest resolves
 * `snapshotSerializers`, `runner`, `snapshotEnvironment` and `diff` when it
 * resolves the config, so a package any of them names shows as
 * `<dir>/node_modules/<name>/…`.
 */
function configModules(config: ModuleConfig): AbsolutePath[] {
  const serializers = Array.isArray(config.snapshotSerializers) ? config.snapshotSerializers : [];
  const values = [...serializers, config.runner, config.snapshotEnvironment, config.diff];
  return values.filter(
    (value): value is AbsolutePath => typeof value === "string" && isAbsolute(value),
  );
}

/**
 * Import and `require` specifiers of a config file, and whether it loads
 * something no specifier names (`require.resolve` and the like). One the
 * lexer cannot read yields only its `require`s; its imports were bundled by
 * Vite already, so a parse failure here is not a broken config.
 */
async function loadsOf(file: AbsolutePath): Promise<{ specifiers: string[]; unnamed: boolean }> {
  let source: string;
  try {
    source = await readFile(file, "utf8");
  } catch {
    return { specifiers: [], unnamed: false };
  }
  const specifiers: string[] = [];
  try {
    const [imports] = parse(source, file);
    for (const record of imports) {
      if (record.type === "import-meta" || record.specifier === undefined) continue;
      if (record.type === "dynamic" ? !record.probablyTypeOnly : !record.typeOnly) {
        specifiers.push(record.specifier);
      }
    }
  } catch {
    // Unreadable to the lexer: the `require` scan below still runs.
  }
  const loads = sourceLoads(source);
  specifiers.push(...loads.requires);
  return { specifiers, unnamed: loads.unnamed };
}

/** A directory relative to the worktree root, `""` for the root, `null` outside it. */
function directoryOf(dir: AbsolutePath, paths: WorktreePaths): RelativePath | null {
  return dir === paths.root ? "" : paths.toRelative(dir);
}
