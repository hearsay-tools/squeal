import {
  compileTestPatterns,
  discoveryWithoutAbsolute,
  readsAsInputGlob,
  withoutAbsoluteOperands,
} from "../keys/test-patterns.js";
import type { ExportedTestPatterns } from "../store/transfer-bundle.js";
import type { ProjectName } from "../types/common.js";
import type { NodeTestProject, Policy } from "../types/policy.js";
import type { NamedPart } from "./export-check.js";

/*
 * Spec 018 D36 (row 018-89): each exported project's test-file patterns and
 * the root's project-discovery globs, as `ci export` writes them beside the
 * environments (`bundleOf`). Vitest's come from its parts, where the run
 * recorded them (`PartProject.testPatterns`); node:test's from the
 * checkout's `nodeTest` entry, as its adapter lists the entry's files
 * (`listTestFiles`).
 */

/** What `bundleOf` writes beside the environments. */
export interface ExportPatterns {
  /** By project; a project without an entry gets no `testPatterns`. */
  readonly testPatterns: ReadonlyMap<ProjectName, ExportedTestPatterns>;
  /** `ResultsBundle.projectDiscovery`; absent: none recorded. */
  readonly projectDiscovery?: Readonly<Record<string, readonly string[]>>;
}

export const NO_PATTERNS: ExportPatterns = { testPatterns: new Map() };

/**
 * The directories node:test's listing never enters, at any depth
 * (`adapter-files.ts`, `SKIPPED`), as excludes: the name itself and every
 * path below it.
 */
const NODE_TEST_SKIPPED = ["**/node_modules", "**/node_modules/**", "**/.git", "**/.git/**"];

/** The patterns of `vitestParts`' projects and of every `nodeTest` entry of `policy`. */
export function exportPatterns(vitestParts: readonly NamedPart[], policy: Policy): ExportPatterns {
  const testPatterns = new Map<ProjectName, ExportedTestPatterns>();
  for (const entry of policy.nodeTest) {
    const patterns = nodeTestPatterns(entry);
    if (patterns !== undefined) testPatterns.set(entry.name as ProjectName, patterns);
  }
  const vitest = new Map<ProjectName, ExportedTestPatterns>();
  const discovered = new Map<string, readonly string[]>();
  let unsafe = false;
  for (const { part } of vitestParts) {
    for (const project of part.projects) {
      const name = project.descriptor.project;
      // D2 (review 0.1.786 B2): a part is read from disk; its globs pass the same rule as the recorder's.
      const recorded =
        project.testPatterns === undefined
          ? undefined
          : withoutAbsoluteOperands(project.testPatterns);
      if (recorded !== undefined) {
        const held = vitest.get(name);
        vitest.set(name, held === undefined ? recorded : agreed(held, recorded));
      }
      const globs = project.projectDiscovery;
      if (globs === undefined) continue;
      if (discoveryWithoutAbsolute(globs) === undefined) unsafe = true;
      else discovered.set(JSON.stringify(globs), globs);
    }
  }
  for (const [name, patterns] of vitest) testPatterns.set(name, patterns);
  // Parts that disagree on the root's globs, or one holding an absolute operand, record none.
  const [only] = discovered.values();
  const discovery = !unsafe && discovered.size === 1 ? only : undefined;
  return {
    testPatterns,
    ...(discovery === undefined ? {} : { projectDiscovery: { vitest: discovery } }),
  };
}

/** `held`, marked unsupported when another part of the project recorded other patterns. */
function agreed(held: ExportedTestPatterns, other: ExportedTestPatterns): ExportedTestPatterns {
  return JSON.stringify(held) === JSON.stringify(other) ? held : { ...held, unsupported: true };
}

/**
 * A `nodeTest` entry's patterns: its `include` and `exclude` from its
 * `cwd`, with the directories its listing skips; `undefined` when its `cwd`
 * is outside the repository. Its adapter matches with `createInputMatcher`,
 * so a glob the shared compiler reads otherwise marks them unsupported.
 */
export function nodeTestPatterns(entry: NodeTestProject): ExportedTestPatterns | undefined {
  const cwd = relativeCwd(entry.cwd);
  if (cwd === null) return undefined;
  const own = [...entry.include, ...(entry.exclude ?? [])];
  // D2 (review 0.1.786 B2): a glob with an absolute operand is left out, never written.
  const patterns = withoutAbsoluteOperands({
    ...(cwd === "" ? {} : { cwd }),
    include: [...entry.include],
    exclude: [...(entry.exclude ?? []), ...NODE_TEST_SKIPPED],
    dot: true,
  });
  if (patterns === undefined) return undefined;
  const unsupported =
    !own.every(readsAsInputGlob) || typeof compileTestPatterns(patterns) !== "function";
  return unsupported ? { ...patterns, unsupported: true } : patterns;
}

/** `cwd` relative to the root without `./` or a trailing slash; `""` the root; `null` outside it. */
function relativeCwd(cwd: string | undefined): string | null {
  if (cwd === undefined) return "";
  if (cwd.startsWith("/") || cwd.startsWith("\\") || /^[A-Za-z]:/.test(cwd)) return null;
  const segments = cwd.split("/").filter((segment) => segment !== "" && segment !== ".");
  if (segments.includes("..")) return null;
  return segments.join("/");
}
