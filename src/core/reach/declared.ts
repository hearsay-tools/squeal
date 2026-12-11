import { compileInputGlob, createInputMatcher } from "../keys/glob.js";
import type { RelativePath } from "../types/common.js";
import type { PolicyInputs } from "../types/policy.js";

/*
 * Spec 015 D11 as amended 2026-12-07 (row 015-134, closes row 015-124's
 * per-pair matching): each `squeal.config.json` `inputs` rule compiled
 * once. A list gives one rule per input glob to every test file; a map
 * entry gives one rule per input glob to the test files its glob matches,
 * as `createDeclaredInputs` selects them. Each input glob is matched once
 * against the present paths and each test glob once against the test
 * paths, so a (test file, path) lookup is two set reads. Spec 018 D35:
 * a `!` glob of an entry takes its paths out of the entry's earlier
 * positive globs' rules (`keptAfter`) and gives no rule itself.
 */

/** One input glob of one entry, with what it matched. */
export interface DeclaredRule {
  /** The test-file glob of a map entry; `null` for the list shape. */
  readonly tests: string | null;
  readonly input: string;
  /** Indexes, in the suite given, of the test files it applies to. */
  readonly testIndexes: ReadonlySet<number>;
  /** Present paths its input glob matches and no later `!` glob of its entry removes. */
  readonly paths: ReadonlySet<RelativePath>;
}

export interface DeclaredIndex {
  readonly rules: readonly DeclaredRule[];
  /** The rules that give `path` to the test file at `testIndex`; empty when none does. */
  patternsFor(testIndex: number, path: RelativePath): readonly DeclaredRule[];
  /** Every path the rules give the test file at `testIndex`. */
  pathsFor(testIndex: number): ReadonlySet<RelativePath>;
  /** The index without every rule whose input glob is one of `removed` (`--without-input`). */
  withoutPatterns(removed: readonly string[]): DeclaredIndex;
}

/** Compiles `inputs` against `presentPaths` for the test files at `suite`'s indexes. */
export function buildDeclaredIndex(
  inputs: PolicyInputs,
  presentPaths: Iterable<RelativePath>,
  suite: readonly RelativePath[],
): DeclaredIndex {
  const present = [...presentPaths];
  const entries: readonly { tests: string | null; globs: readonly string[] }[] = Array.isArray(
    inputs,
  )
    ? [{ tests: null, globs: inputs as readonly string[] }]
    : Object.entries(inputs as Readonly<Record<string, readonly string[]>>).map(
        ([tests, globs]) => ({ tests, globs }),
      );
  const matched = new Map<string, ReadonlySet<RelativePath>>();
  const pathsOf = (glob: string) => {
    let paths = matched.get(glob);
    if (paths === undefined) {
      const { pattern } = compileInputGlob(glob);
      paths = new Set(present.filter((path) => pattern.test(path)));
      matched.set(glob, paths);
    }
    return paths;
  };
  const every = new Set(suite.keys());
  const rules = entries.flatMap(({ tests, globs }) => {
    const applies = tests === null ? null : createInputMatcher([tests]);
    const testIndexes =
      applies === null
        ? every
        : new Set([...suite.keys()].filter((i) => applies(suite[i] as RelativePath)));
    return globs.flatMap((input, at): DeclaredRule[] =>
      input.startsWith("!")
        ? []
        : [{ tests, input, testIndexes, paths: keptAfter(pathsOf(input), globs.slice(at + 1)) }],
    );
  });
  return indexOf(rules);
}

/**
 * Spec 018 D35: the paths of a positive glob that no `!` glob after it in
 * the same entry removes. A `!` glob gives no rule of its own; a path stays
 * declared while one rule still holds it, so dropping a positive glob
 * (`--without-input`) leaves exactly the paths the entry's other globs keep.
 */
function keptAfter(
  paths: ReadonlySet<RelativePath>,
  later: readonly string[],
): ReadonlySet<RelativePath> {
  const removing = later.filter((glob) => glob.startsWith("!")).map(compileInputGlob);
  if (removing.length === 0) return paths;
  return new Set([...paths].filter((path) => !removing.some((g) => g.pattern.test(path))));
}

function indexOf(rules: readonly DeclaredRule[]): DeclaredIndex {
  const byPath = new Map<RelativePath, DeclaredRule[]>();
  for (const rule of rules) {
    for (const path of rule.paths) {
      const known = byPath.get(path);
      if (known === undefined) byPath.set(path, [rule]);
      else known.push(rule);
    }
  }
  const perTest = new Map<number, ReadonlySet<RelativePath>>();
  const index: DeclaredIndex = {
    rules,
    patternsFor(testIndex, path) {
      const found = byPath.get(path);
      if (found === undefined) return [];
      return found.filter((rule) => rule.testIndexes.has(testIndex));
    },
    pathsFor(testIndex) {
      let paths = perTest.get(testIndex);
      if (paths === undefined) {
        const all = new Set<RelativePath>();
        for (const rule of rules) {
          if (rule.testIndexes.has(testIndex)) for (const path of rule.paths) all.add(path);
        }
        paths = all;
        perTest.set(testIndex, paths);
      }
      return paths;
    },
    withoutPatterns(removed) {
      if (removed.length === 0) return index;
      const drop = new Set(removed);
      return indexOf(rules.filter((rule) => !drop.has(rule.input)));
    },
  };
  return index;
}
