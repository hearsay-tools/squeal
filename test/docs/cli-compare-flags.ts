/**
 * Row 005-167: the flag half of `compare`. A flag literal in a CLI file
 * must belong to a command whose code reaches the file; a flag in a
 * command's own or parser file must be that command's; a listed flag must
 * still be in its help or parser.
 */
import { CATALOG_FILE, type CatalogCommand } from "./cli-catalog.js";
import type { Classes, Discovered } from "./cli-compare.js";

export const CLASSES = "test/docs/cli-classes.ts";
/** The help and version forms `main` answers before any command. */
export const UNIVERSAL = ["--help", "--version"];

/** The paths whose code reaches `file`, each with its listed flags. */
function flagsReaching(
  file: string,
  catalog: readonly CatalogCommand[],
  found: Discovered,
  classes: Classes,
): Set<string> {
  const allowed = new Set<string>(UNIVERSAL);
  for (const alias of Object.keys(classes.aliases)) if (alias.startsWith("-")) allowed.add(alias);
  const reaches = (path: string) => {
    const head = path.split(" ")[0] ?? "";
    return found.closures.get(head)?.has(file) === true;
  };
  for (const entry of catalog) {
    if (reaches(entry.name)) for (const flag of entry.flags) allowed.add(flag.name);
  }
  for (const [path, internal] of Object.entries(classes.internal)) {
    if (reaches(path)) for (const flag of internal.flags) allowed.add(flag);
  }
  return allowed;
}

export function literalProblems(
  catalog: readonly CatalogCommand[],
  found: Discovered,
  classes: Classes,
): string[] {
  const problems: string[] = [];
  for (const [file, literals] of found.literals) {
    const allowed = flagsReaching(file, catalog, found, classes);
    const foreign = new Set((classes.foreign[file] ?? []).flatMap((group) => group.flags));
    for (const flag of literals) {
      if (!allowed.has(flag) && !foreign.has(flag)) {
        problems.push(
          `${file} reads "${flag}", which no command reaching it lists: add it to that command's flags in ${CATALOG_FILE}, or classify it in ${CLASSES}`,
        );
      }
    }
    for (const flag of foreign) {
      if (!literals.includes(flag))
        problems.push(`${CLASSES}: stale foreign flag "${flag}" of ${file}`);
    }
  }
  for (const file of Object.keys(classes.foreign)) {
    if (!found.literals.has(file))
      problems.push(`${CLASSES}: foreign flags of ${file}, which does not exist`);
  }
  for (const entry of catalog) {
    const head = entry.name.split(" ")[0] ?? "";
    const reach = found.closures.get(head);
    if (reach === undefined) continue;
    const seen = seenBy(entry.name, reach, found);
    const help = found.help.get(entry.name)?.flags ?? new Set<string>();
    for (const flag of entry.flags) {
      if (!seen.has(flag.name) && !help.has(flag.name)) {
        problems.push(
          `${CATALOG_FILE}: stale flag "${flag.name}" of "${entry.name}": neither its help nor its parser has it`,
        );
      }
    }
  }
  return problems;
}

/**
 * Each flag a command's own or parser files read must be that command's:
 * listed on one of its paths, an internal path's flag, or classified.
 */
export function ownProblems(
  catalog: readonly CatalogCommand[],
  found: Discovered,
  classes: Classes,
): string[] {
  const problems: string[] = [];
  for (const [command, files] of found.parsers) {
    if (Object.hasOwn(classes.aliases, command)) continue;
    const allowed = commandFlags(command, catalog, classes);
    const notOwn = classes.notOwn[command] ?? {};
    for (const file of files) {
      const excused = new Set([...foreignFlags(file, classes), ...(notOwn[file]?.flags ?? [])]);
      for (const flag of found.literals.get(file) ?? []) {
        if (!allowed.has(flag) && !excused.has(flag)) {
          problems.push(
            `${CATALOG_FILE}: "${command}" lacks flag "${flag}", which ${file} parses for it; add it, or classify it in ${CLASSES} NOT_OWN`,
          );
        }
      }
    }
    problems.push(...staleNotOwn(command, files, found, classes));
  }
  for (const command of Object.keys(classes.notOwn)) {
    if (!found.parsers.has(command) && !found.scopes.has(command)) {
      problems.push(`${CLASSES}: NOT_OWN names "${command}", which is not registered`);
    }
  }
  return problems;
}

/**
 * The flag literals a listed flag of `path` may live in: a subcommand's
 * serving code and direct handler and parser files, not their imports
 * (row 005-172); otherwise its command's whole closure.
 */
function seenBy(path: string, reach: ReadonlySet<string>, found: Discovered): Set<string> {
  const scope = found.scopes.get(path);
  const files = scope === undefined ? [...reach] : scope.reach;
  const literals = files.flatMap((file) => found.literals.get(file) ?? []);
  return new Set([...(scope?.inline.flags ?? []), ...literals]);
}

/**
 * Row 005-172: each literal a public subcommand's serving code or own
 * files read is that path's flag, not only a sibling's, or is classified
 * (`FOREIGN` for the file, `NOT_OWN` under the path).
 */
export function pathProblems(
  catalog: readonly CatalogCommand[],
  found: Discovered,
  classes: Classes,
): string[] {
  const problems: string[] = [];
  const entries = new Map(catalog.map((entry) => [entry.name, entry]));
  for (const [path, scope] of found.scopes) {
    const entry = entries.get(path);
    if (entry === undefined || Object.hasOwn(classes.internal, path)) continue;
    const allowed = new Set([...universal(classes), ...entry.flags.map((flag) => flag.name)]);
    const read: [string, readonly string[]][] = [
      [scope.inline.file, scope.inline.flags],
      ...scope.own.map((file): [string, readonly string[]] => [
        file,
        found.literals.get(file) ?? [],
      ]),
    ];
    const notOwn = classes.notOwn[path] ?? {};
    const reported = new Set<string>();
    for (const [file, flags] of read) {
      const excused = new Set([...foreignFlags(file, classes), ...(notOwn[file]?.flags ?? [])]);
      for (const flag of flags) {
        const line = `${CATALOG_FILE}: "${path}" lacks flag "${flag}", which ${file} parses for it; add it, or classify it in ${CLASSES} NOT_OWN`;
        if (!allowed.has(flag) && !excused.has(flag) && !reported.has(line)) {
          reported.add(line);
          problems.push(line);
        }
      }
    }
    for (const [file, { flags }] of Object.entries(notOwn)) {
      const literals = read.filter(([f]) => f === file).flatMap(([, l]) => l);
      for (const flag of flags.filter((f) => !literals.includes(f))) {
        problems.push(`${CLASSES}: stale NOT_OWN "${flag}" of ${file} for "${path}"`);
      }
    }
  }
  return problems;
}

/** The universal forms and the dash aliases, which every command takes. */
function universal(classes: Classes): string[] {
  return [...UNIVERSAL, ...Object.keys(classes.aliases).filter((alias) => alias.startsWith("-"))];
}

/** The flags of every catalog and internal path under `command`, with the universal forms. */
function commandFlags(
  command: string,
  catalog: readonly CatalogCommand[],
  classes: Classes,
): Set<string> {
  const allowed = new Set<string>(UNIVERSAL);
  for (const alias of Object.keys(classes.aliases)) if (alias.startsWith("-")) allowed.add(alias);
  const under = (path: string) => path === command || path.startsWith(`${command} `);
  for (const entry of catalog.filter((e) => under(e.name))) {
    for (const flag of entry.flags) allowed.add(flag.name);
  }
  for (const [path, internal] of Object.entries(classes.internal)) {
    if (under(path)) for (const flag of internal.flags) allowed.add(flag);
  }
  return allowed;
}

function foreignFlags(file: string, classes: Classes): string[] {
  return (classes.foreign[file] ?? []).flatMap((group) => group.flags);
}

function staleNotOwn(
  command: string,
  files: readonly string[],
  found: Discovered,
  classes: Classes,
): string[] {
  const problems: string[] = [];
  for (const [file, { flags }] of Object.entries(classes.notOwn[command] ?? {})) {
    const literals = files.includes(file) ? (found.literals.get(file) ?? []) : [];
    for (const flag of flags.filter((f) => !literals.includes(f))) {
      problems.push(`${CLASSES}: stale NOT_OWN "${flag}" of ${file} for "${command}"`);
    }
  }
  return problems;
}
