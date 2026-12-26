import { realpathSync } from "node:fs";
import { isAbsolute } from "node:path";
import { fileURLToPath } from "node:url";
import type { DevEnvironment } from "vite";
import type { Vitest } from "vitest/node";
import type { WorktreePaths } from "../../core/fs/worktree-paths.js";
import type { AbsolutePath } from "../../core/types/common.js";
import type { TestFileRef } from "../../core/types/keys.js";
import { outsideOf } from "../observe/outside.js";
import { environments, sourceOf } from "./sources.js";

/** What the workers of one run asked an environment for. */
interface Asked {
  /** What each URL was served from: a worker that has the module already gets no file. */
  readonly served: Map<string, string>;
  /** By file, those that imported it, also by a computed name, which the module graph lacks. */
  readonly importers: Map<string, Set<string>>;
}

/**
 * Row 032-880: the modules that a run loaded from outside the worktree, by their real paths. Vite
 * serves them, so the recorder in the worker sees no load.
 */
export class OutsideImports {
  readonly #asked = new Map<DevEnvironment, Asked>();

  constructor(private readonly paths: WorktreePaths) {}

  /** `answer` is what `environment` served for `url`; no importer for a file that Vitest itself loads. */
  served(url: string, answer: unknown, importer: string | undefined, from: DevEnvironment): void {
    const asked = this.#asked.get(from) ?? { served: new Map(), importers: new Map() };
    this.#asked.set(from, asked);
    const file = fileOf(answer) ?? asked.served.get(url);
    if (file === undefined) return;
    asked.served.set(url, file);
    const importers = asked.importers.get(file) ?? new Set();
    asked.importers.set(file, importers);
    importers.add(importer === undefined ? "" : importing(importer, this.paths));
  }

  /** What each of `testFiles` reached. Read before the instance can close. */
  take(
    vitest: Vitest,
    testFiles: readonly TestFileRef[],
  ): { testFile: TestFileRef; outside: AbsolutePath[] }[] {
    const tests = new Map(testFiles.map((file) => [this.paths.toAbsolute(file.path), file]));
    const isTest = (path: string) => tests.has(path as AbsolutePath);
    const found = new Map(testFiles.map((file) => [file, new Set<AbsolutePath>()]));
    const add = (file: AbsolutePath, to: Iterable<TestFileRef>) => {
      for (const test of to) found.get(test)?.add(file);
    };
    for (const { config } of vitest.projects) {
      for (const setup of [config.globalSetup, config.setupFiles].flat()) {
        const file = typeof setup === "string" ? this.#outside(setup) : undefined;
        if (file !== undefined) add(file, testFiles);
      }
    }
    // It measures the tests, and no result rests on it.
    const { customProviderModule: provider } = vitest.config.coverage as {
      customProviderModule?: string;
    };
    for (const environment of environments(vitest)) {
      const { fileToModulesMap } = environment.moduleGraph;
      const asked = this.#asked.get(environment)?.importers ?? new Map<string, Set<string>>();
      for (const name of new Set([...fileToModulesMap.keys(), ...asked.keys()])) {
        const file = this.#outside(name);
        if (file === undefined) continue;
        const above = importersOf(name, environment, asked);
        const reached = [...above].flatMap((path) => tests.get(path as AbsolutePath) ?? []);
        // What a setup file loads counts for all, and what this run loaded for no test it knows.
        const setup = (path: string) =>
          path !== provider && !isTest(path) && asked.get(path)?.has("");
        const shared = [...above].some(setup);
        const unknown = reached.length === 0 && asked.has(name) && !above.has(provider ?? "");
        add(file, shared || unknown ? testFiles : reached);
      }
    }
    this.#asked.clear();
    return [...found].flatMap(([testFile, files]) =>
      files.size === 0 ? [] : [{ testFile, outside: [...files] }],
    );
  }

  #outside(file: string): AbsolutePath | undefined {
    if (this.paths.isProjectFile(file as AbsolutePath)) return undefined;
    return outsideOf([real(file)], this.paths)[0];
  }
}

/** Every file above `file`. */
function importersOf(
  file: string,
  environment: DevEnvironment,
  asked: ReadonlyMap<string, ReadonlySet<string>>,
): Set<string> {
  const files = new Set([file]);
  for (const path of files) {
    for (const importer of asked.get(path) ?? []) files.add(importer);
    for (const module of environment.moduleGraph.getModulesByFile(path) ?? []) {
      for (const { file: above } of module.importers) if (above !== null) files.add(above);
    }
  }
  return files;
}

/** The importer as a file, as the module graph names it. */
function importing(importer: string, paths: WorktreePaths): string {
  const id = importer.replace(QUERY, "");
  const path = id.startsWith("file:") ? fileURLToPath(id) : id.replace(/^\/@fs\//, "/");
  return sourceOf(path, paths) ?? path;
}

/** The file of a served module, one that Node is to load itself among them. */
function fileOf(answer: unknown): string | null {
  const { file, externalize } = (answer ?? {}) as { file?: unknown; externalize?: unknown };
  if (typeof file === "string") return file;
  if (typeof externalize !== "string") return null;
  const path = externalize.replace(QUERY, "");
  if (path.startsWith("file:")) return fileURLToPath(path);
  // `/@vite/client` is no file.
  return isAbsolute(path) && !path.startsWith("/@") ? path : null;
}

const QUERY = /[?#].*$/s;

function real(path: string): string {
  try {
    return realpathSync(path);
  } catch {
    return path;
  }
}
