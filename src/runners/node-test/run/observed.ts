import { realpathSync, statSync } from "node:fs";
import { dirname, isAbsolute, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { compare } from "../../../core/fs/compare.js";
import type { WorktreePaths } from "../../../core/fs/worktree-paths.js";
import type { AbsolutePath, RelativePath } from "../../../core/types/common.js";
import type { TestFileRef } from "../../../core/types/keys.js";
import { writtenAbove } from "../../observe/inputs.js";
import { outsideOf } from "../../observe/outside.js";

/**
 * The project files one test file's run loaded, from the recorder's edges
 * (spec 003 D5): its own process, the `node --test` child, and the processes
 * the test spawns (004 D5; every project's since row 020-36). Worktree-relative, sorted,
 * `node_modules` and paths outside the worktree left out.
 */
export interface ObservedClosure {
  readonly testFile: TestFileRef;
  /** Reachable from the test file, the test file included. */
  readonly paths: readonly RelativePath[];
  /** Reachable from the preloads (`--import`, `--require`), which go to the environment hash (D3). */
  readonly preloadPaths: readonly RelativePath[];
  /**
   * Of `paths`, those a process the test file started loaded (spec 016 D4,
   * row 007-56): one hop from the test file, as a static import is.
   */
  readonly direct: readonly RelativePath[];
  /** The directories the run's processes created or removed above a path of `paths` (016 D4). */
  readonly written: readonly RelativePath[];
  /** What it and its preloads loaded from outside the worktree, by its real path (032-880). */
  readonly outside: readonly AbsolutePath[];
}

interface Edge {
  readonly parent: string | null;
  readonly url: string;
  readonly inputs: readonly string[];
  /** The specifier as the importer wrote it. */
  readonly specifier: string | null;
  /** Resolved before the test file's own entry point, so a project preload made it (the recorder's phase). */
  readonly preload: boolean;
}

/**
 * Reachability over the edges of one file's run (`graphs`: the recorder's
 * NDJSON files, one per process). An import whose parent is no loaded
 * module (an `--import` resolves from the cwd's directory URL, a `--require`
 * and an entry point from none) roots the preloads when its specifier is one
 * of `preloads`, the `--import` and `--require` values of the project's argv
 * and `NODE_OPTIONS`, or when the recorder saw it before the test file's entry
 * point in the test file's own main thread: a preload's
 * `createRequire(<package.json>)` load (004 review S1). Every other such root
 * is the test file's, since one run runs one test file (lessons.md defect 3):
 * the test's own `createRequire(<package.json>)` load, a spawned process's
 * entry point, or what a worker or a spawned process loads before its entry
 * (004 re-review S2, S3). `null` when the recorder saw nothing of the test file: a Node
 * without `module.registerHooks`, or a process that never loaded it.
 *
 * Spec 016 D4: the file whose edges reach the test file's entry is the test
 * file's own process, its worker threads included; what each other process
 * loaded from its own non-preload roots, over its own edges, is `direct`: a
 * process the test started (004 D5, 020 D12.6). The
 * `node --test` parent's loads are its preloads.
 */
export function observedClosure(
  testFile: TestFileRef,
  absolute: AbsolutePath,
  graphs: readonly string[],
  preloads: ReadonlySet<string>,
  paths: WorktreePaths,
): ObservedClosure | null {
  const processes = graphs.map(parseLines);
  const edges = processes.flatMap((p) => p.edges);
  const entry = pathToFileURL(real(absolute)).href;
  const holdsEntry = (p: Lines) => p.edges.some((e) => e.url === entry || e.parent === entry);
  if (!processes.some(holdsEntry)) return null;
  const ofPreload = (e: Edge) => e.preload || (e.specifier !== null && preloads.has(e.specifier));
  const { fileRoots, preloadRoots, children } = rooted(edges, ofPreload, entry);
  const own = reach(fileRoots, children);
  const loaded = projectPaths(own, paths);
  const before = reach(preloadRoots, children);
  const direct = new Set<RelativePath>();
  for (const other of processes.filter((p) => !holdsEntry(p))) {
    const started = rooted(other.edges, ofPreload, null);
    const reached = reach(started.fileRoots, started.children);
    for (const path of projectPaths(reached, paths)) direct.add(path);
  }
  return {
    testFile,
    paths: loaded,
    preloadPaths: projectPaths(before, paths),
    direct: loaded.filter((path) => direct.has(path)),
    written: writtenAbove(loaded, new Set(processes.flatMap((p) => p.written)), paths),
    outside: outsideOf(filesOf([...own, ...before]), paths),
  };
}

/**
 * The roots of `edges`: an import whose parent is no loaded module, a
 * preload's when `ofPreload` says so, else the test file's, `entry` first.
 */
function rooted(edges: readonly Edge[], ofPreload: (e: Edge) => boolean, entry: string | null) {
  const children = new Map<string, string[]>();
  for (const { parent, url, inputs } of edges) {
    if (parent === null) continue;
    children.set(parent, [...(children.get(parent) ?? []), url, ...inputs]);
  }
  const loaded = new Set(edges.map((e) => e.url));
  const fileRoots = entry === null ? [] : [entry];
  const preloadRoots: string[] = [];
  for (const edge of edges) {
    if (edge.url === entry || (edge.parent !== null && loaded.has(edge.parent))) continue;
    (ofPreload(edge) ? preloadRoots : fileRoots).push(edge.url, ...edge.inputs);
  }
  return { fileRoots, preloadRoots, children };
}

/** One process's recorder file: its edges, and the directories it created or removed. */
interface Lines {
  readonly edges: readonly Edge[];
  readonly written: readonly AbsolutePath[];
}

function parseLines(text: string): Lines {
  const edges: Edge[] = [];
  const written: AbsolutePath[] = [];
  for (const line of text.split("\n")) {
    if (line.trim() === "") continue;
    let value: Record<string, unknown>;
    try {
      value = JSON.parse(line) as Record<string, unknown>;
    } catch {
      // a partial last line of a killed process
      continue;
    }
    if (typeof value.written === "string") written.push(value.written);
    const { parent, url, specifier, preload } = value;
    if (typeof url !== "string") continue;
    edges.push({
      parent: typeof parent === "string" ? parent : null,
      url,
      inputs: folderInputs(specifier, parent, url),
      specifier: typeof specifier === "string" ? specifier : null,
      preload: preload === true,
    });
  }
  return { edges, written };
}

/** Node consults these paths without loading them. Keep them on the asking edge,
 * not as loaded modules: a createRequire parent can itself be a package.json. */
function folderInputs(specifier: unknown, parent: unknown, url: string): string[] {
  if (typeof specifier !== "string" || !url.startsWith("file:")) return [];
  let asked: string;
  if (isAbsolute(specifier)) asked = resolve(specifier);
  else {
    if (!/^\.{1,2}(?:\/|$)/.test(specifier)) return [];
    if (typeof parent !== "string" || !parent.startsWith("file:")) return [];
    asked = resolve(dirname(fileURLToPath(parent)), specifier);
  }
  // Ordinary file, including its extensionless spelling. A basename match alone
  // is not enough: box/package.json can point to nested/box.js (032-886).
  const loaded = fileURLToPath(url);
  if (loaded.startsWith(asked) && /^(\.(js|json|node))?$/.test(loaded.slice(asked.length)))
    return [];
  if (!statSync(asked, { throwIfNoEntry: false })?.isDirectory()) return [];
  const files = [join(asked, "package.json")];
  if (!/(^|\/)\.{0,2}$/.test(specifier)) {
    for (const ext of [".js", ".json", ".node"]) files.push(asked + ext);
  }
  return files.map((file) => pathToFileURL(file).href);
}

function reach(roots: readonly string[], children: ReadonlyMap<string, readonly string[]>) {
  const seen = new Set(roots);
  const stack = [...roots];
  for (let url = stack.pop(); url !== undefined; url = stack.pop()) {
    for (const child of children.get(url) ?? []) {
      if (seen.has(child)) continue;
      seen.add(child);
      stack.push(child);
    }
  }
  return seen;
}

function* filesOf(urls: Iterable<string>): Iterable<AbsolutePath> {
  for (const url of urls) {
    // a loader may add a query, as tsx does for some namespaces
    if (url.startsWith("file:")) yield fileURLToPath(url.replace(/[?#].*$/, "")) as AbsolutePath;
  }
}

function projectPaths(urls: Iterable<string>, paths: WorktreePaths): RelativePath[] {
  const out = new Set<RelativePath>();
  for (const file of filesOf(urls)) {
    if (!paths.isProjectFile(file)) continue;
    const relative = paths.toRelative(file);
    if (relative !== null) out.add(relative);
  }
  return [...out].sort(compare);
}

/** Node resolves the entry point to its real path; the recorder's URLs are real paths. */
function real(path: AbsolutePath): AbsolutePath {
  try {
    return realpathSync(path);
  } catch {
    return path;
  }
}
