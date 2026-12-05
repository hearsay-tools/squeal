import { realpathSync } from "node:fs";
import type { AbsolutePath, RelativePath } from "../../../core/types/common.js";
import type { FileImports, InvalidatedPath, RunnerPackages } from "../../../core/types/runner.js";
import {
  type AffectedPaths,
  Graph,
  MANIFEST,
  type StaticClosure,
  type TestFileClosure,
} from "../../js-graph/graph.js";
import { readLoaderChain } from "../../js-graph/loader-chain.js";
import { parserReady } from "../../js-graph/parse.js";
import { INPUTS_HINT } from "../../js-graph/preload-notes.js";
import { createResolver } from "../../js-graph/resolver.js";

export type { AffectedPaths, StaticClosure, TestFileClosure } from "../../js-graph/graph.js";
/** The graph's manifest pattern and inputs hint, for the adapter's notes; one import keeps the bundle's module order. */
export { INPUTS_HINT, MANIFEST };

export interface NodeTestGraphOptions {
  /** The worktree root; closures hold paths inside it only. */
  readonly root: AbsolutePath;
  /** The project's `cwd`, from which its preloads resolve. */
  readonly cwd: AbsolutePath;
  /** The project's flags before `--test` (spec 003 D1): loader chain, preloads, conditions. */
  readonly argv: readonly string[];
  /** The project's test files, relative to `root`. */
  readonly testFiles: readonly RelativePath[];
  /** Row 018-66: the project's `TSX_TSCONFIG_PATH`, the tsconfig tsx reads in place of the one found from `cwd`. */
  readonly tsconfigPath?: string | undefined;
}

/**
 * The static module graph of one node:test project (spec 003 D3, D4), built
 * from files alone: es-module-lexer plus enhanced-resolve configured from the
 * loader chain. Every path in and out is relative to the worktree root.
 */
export interface NodeTestGraph {
  /** D3's closure of one listed test file; throws for a file not listed. */
  closure(testFile: RelativePath): TestFileClosure;
  /**
   * Row 011-490 (spec 015 D11): the walk of one listed test file's static
   * closure, each parsed module with its direct worktree imports; throws for
   * a file not listed.
   */
  imports(testFile: RelativePath): FileImports[];
  /** The closure of every `--import` and `--require` preload, for the environment hash. */
  preloads(): StaticClosure;
  /**
   * Task 003-22: the installed packages and builtins the project modules of
   * a test file's static closure import in one hop (001 D3, 001-105). An
   * incomplete closure reports what it saw; a load no specifier names
   * reports `module`, which keys the file by the whole fingerprint.
   */
  packages(testFile: RelativePath): RunnerPackages;
  /** Task 003-22: the preloads' first-hop packages, and the loader chain's as `runner`. */
  environmentPackages(): RunnerPackages;
  /** D4: test files affected by changed paths, split direct and transitive. */
  affected(changed: readonly RelativePath[]): AffectedPaths;
  /**
   * D4: a content change re-parses that file; an add, a delete, or a change
   * to a `package.json`, a `tsconfig.json` or another file a resolution read
   * clears the resolver and re-resolves every closure from cached parses.
   */
  invalidate(paths: readonly InvalidatedPath[]): void;
  /** Replaces the listed test files after `testFiles()` was refreshed. */
  setTestFiles(testFiles: readonly RelativePath[]): void;
  /**
   * Each listed test file whose static closure is incomplete, with the
   * reasons (D3: a computed `import()` or `require()`, an unparsable module).
   */
  incompleteClosures(): readonly (readonly [RelativePath, readonly string[]])[];
  /**
   * Problem notes: an unrecognized loader (a `--loader`, or a bare preload
   * outside the worktree's modules), a preload that may register hooks, a
   * `.js`/`.ts` pair under tsx.
   */
  notes(): readonly string[];
}

export async function createNodeTestGraph(options: NodeTestGraphOptions): Promise<NodeTestGraph> {
  await parserReady;
  const root = realpathSync(options.root);
  const cwd = realpathSync(options.cwd);
  const chain = readLoaderChain(options.argv);
  const resolver = createResolver(chain, root, { cwd, tsconfigPath: options.tsconfigPath });
  const graph = new Graph(root, cwd, chain, resolver);
  graph.build(options.testFiles);
  const loaderNotes = () => [
    ...chain.unrecognized.map(
      (loader) =>
        `node-test: unrecognized loader ${JSON.stringify(loader)} in argv or NODE_OPTIONS; resolving with ${chain.rules === "tsx" ? "tsx's" : "Node's own"} rules`,
    ),
    ...graph.preloadNotes(),
  ];
  return {
    closure: (testFile) => graph.closure(testFile),
    imports: (testFile) => graph.imports(testFile),
    preloads: () => graph.preloads(),
    packages: (testFile) => graph.packages(testFile),
    environmentPackages: () => graph.environmentPackages(),
    affected: (changed) => graph.affected(changed),
    invalidate: (paths) => graph.invalidate(paths),
    setTestFiles: (testFiles) => graph.setTestFiles(testFiles),
    incompleteClosures: () => graph.incompleteClosures(),
    notes: () => [
      ...loaderNotes(),
      ...graph
        .pairs()
        .map(
          ([js, ts]) =>
            `node-test: ${JSON.stringify(js)} and ${JSON.stringify(ts)} both exist; tsx loads either one depending on the importer, Squeal assumes ${JSON.stringify(ts)} (unsupported layout)`,
        ),
    ],
  };
}
