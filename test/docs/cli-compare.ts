/**
 * Row 005-167 (spec 005 D6): the CLI's command paths and flags, discovered
 * from its source and real help, against `reference/commands.json`. Every
 * problem names the file to edit. Pure: the test files read the inputs.
 */
import { CATALOG_FILE, type CatalogCommand } from "./cli-catalog.js";
import {
  ALIASES,
  DISPATCHERS,
  FOREIGN,
  type ForeignFlags,
  INTERNAL,
  type InternalPath,
  NOT_DISPATCHERS,
  NOT_OWN,
  type NotOwn,
} from "./cli-classes.js";
import {
  closure,
  commandEntries,
  dispatchVariables,
  flagLiterals,
  functionBody,
  helpUsages,
  parserFiles,
  registeredCommands,
  type SourceFile,
  stringConstants,
  subcommandWords,
} from "./cli-discovery.js";

const MAIN = "src/cli/main.ts";
const CLASSES = "test/docs/cli-classes.ts";
/** The help and version forms `main` answers before any command. */
const UNIVERSAL = ["--help", "--version"];

/** What the CLI registers, read from its files and printed help. */
export interface Discovered {
  /** Each registered command path and the file that registers it. */
  readonly paths: ReadonlyMap<string, string>;
  /** Each help usage path with the union of its usages' flags and whether it forwards a command. */
  readonly help: ReadonlyMap<string, { flags: Set<string>; forwards: boolean }>;
  /** Each CLI file's flag literals. */
  readonly literals: ReadonlyMap<string, readonly string[]>;
  /** Each registered top-level command's files, `main.ts` included. */
  readonly closures: ReadonlyMap<string, ReadonlySet<string>>;
  /** Files that dispatch on a subcommand word, with the variable. */
  readonly dispatchers: ReadonlyMap<string, readonly string[]>;
  /** Each registered top-level command's own and parser files (`parserFiles`). */
  readonly parsers: ReadonlyMap<string, readonly string[]>;
}

/** The classification `compare` reads; the tests swap parts of it. */
export interface Classes {
  readonly internal: Readonly<Record<string, InternalPath>>;
  readonly aliases: Readonly<Record<string, string>>;
  readonly dispatchers: Readonly<Record<string, { command: string; variable: string }>>;
  readonly notDispatchers: Readonly<Record<string, string>>;
  readonly foreign: Readonly<Record<string, readonly ForeignFlags[]>>;
  readonly notOwn: Readonly<Record<string, Readonly<Record<string, NotOwn>>>>;
}

export const CLASSES_NOW: Classes = {
  internal: INTERNAL,
  aliases: ALIASES,
  dispatchers: DISPATCHERS,
  notDispatchers: NOT_DISPATCHERS,
  foreign: FOREIGN,
  notOwn: NOT_OWN,
};

/**
 * Reads the registered paths, help and flag literals. `files` is every
 * `.ts` file under `src/cli`, plus any file holding a constant a
 * dispatcher compares with; `helps` is `squeal --help` and each command's
 * `--help` as `main` prints them.
 */
export function discover(
  files: ReadonlyMap<string, SourceFile>,
  helps: readonly string[],
  classes: Classes = CLASSES_NOW,
): Discovered {
  const main = files.get(MAIN);
  if (main === undefined) throw new Error(`${MAIN} is not among the files read`);
  const paths = new Map<string, string>();
  const constants = stringConstants([...files.values()]);
  for (const command of registeredCommands(main.text)) {
    const dispatcher = Object.entries(classes.dispatchers).find(([, d]) => d.command === command);
    if (dispatcher === undefined) {
      paths.set(command, MAIN);
      continue;
    }
    const [file, { variable }] = dispatcher;
    const text = files.get(file)?.text;
    if (text === undefined) throw new Error(`${CLASSES}: dispatcher ${file} does not exist`);
    for (const word of subcommandWords(text, variable, constants))
      paths.set(`${command} ${word}`, file);
  }
  const body = functionBody(main.text, "main") ?? "";
  for (const word of subcommandWords(body, "first", constants)) paths.set(word, MAIN);

  const help = new Map<string, { flags: Set<string>; forwards: boolean }>();
  for (const usage of helps.flatMap((text) => helpUsages(text))) {
    const entry = help.get(usage.path) ?? { flags: new Set<string>(), forwards: false };
    for (const flag of usage.flags) entry.flags.add(flag);
    entry.forwards ||= usage.forwards;
    help.set(usage.path, entry);
  }

  const literals = new Map<string, readonly string[]>();
  const dispatchers = new Map<string, readonly string[]>();
  for (const [path, file] of files) {
    if (!path.startsWith("src/cli/")) continue;
    literals.set(path, flagLiterals(file.text));
    const variables = dispatchVariables(file.text);
    if (variables.length > 0) dispatchers.set(path, variables);
  }
  const closures = new Map<string, ReadonlySet<string>>();
  for (const [command, modules] of commandEntries(main.text)) {
    const reach = new Set<string>([MAIN]);
    for (const module of modules) for (const path of closure(module, files)) reach.add(path);
    closures.set(command, reach);
  }
  return { paths, help, literals, closures, dispatchers, parsers: parserFiles(main.text, files) };
}

/** The catalog path an alias or path stands for; `null` for internal paths. */
function canonical(path: string, classes: Classes): string | null {
  if (Object.hasOwn(classes.internal, path)) return null;
  const [head = "", ...rest] = path.split(" ");
  const alias = classes.aliases[head];
  return alias === undefined ? path : [alias, ...rest].join(" ");
}

/** Each problem as one line naming the file to edit; empty when the catalog matches. */
export function compare(
  catalog: readonly CatalogCommand[],
  found: Discovered,
  classes: Classes = CLASSES_NOW,
): string[] {
  const problems: string[] = [];
  const entries = new Map(catalog.map((entry) => [entry.name, entry]));
  const publicPaths = new Map<string, string>();
  for (const [path, file] of found.paths) {
    const target = canonical(path, classes);
    if (target !== null && target === path) publicPaths.set(path, file);
    else if (target !== null && !found.paths.has(target) && !hasChild(found.paths, target)) {
      problems.push(`${CLASSES}: alias "${path}" stands for "${target}", which is not registered`);
    }
  }
  for (const [path, file] of publicPaths) {
    if (!entries.has(path)) {
      problems.push(
        `${CATALOG_FILE}: missing command "${path}" (registered in ${file}); add an entry, or classify it in ${CLASSES}`,
      );
    }
  }
  for (const name of entries.keys()) {
    if (Object.hasOwn(classes.internal, name)) {
      problems.push(
        `${CATALOG_FILE}: "${name}" is an internal command (${CLASSES}); remove its entry`,
      );
    } else if (!publicPaths.has(name)) {
      problems.push(
        `${CATALOG_FILE}: stale command "${name}": the CLI registers no such path; remove or rename it`,
      );
    }
  }
  for (const path of Object.keys(classes.internal)) {
    if (!found.paths.has(path))
      problems.push(`${CLASSES}: stale internal command "${path}": not registered`);
  }
  for (const alias of Object.keys(classes.aliases)) {
    if (!found.paths.has(alias) && !hasChild(found.paths, alias)) {
      problems.push(`${CLASSES}: stale alias "${alias}": not registered`);
    }
  }
  problems.push(...helpProblems(entries, found, classes));
  problems.push(...literalProblems(catalog, found, classes));
  problems.push(...dispatchProblems(found, classes));
  problems.push(...ownProblems(catalog, found, classes));
  return problems;
}

function hasChild(paths: ReadonlyMap<string, string>, command: string): boolean {
  return [...paths.keys()].some((path) => path.startsWith(`${command} `));
}

function helpProblems(
  entries: ReadonlyMap<string, CatalogCommand>,
  found: Discovered,
  classes: Classes,
): string[] {
  const problems: string[] = [];
  for (const [path, { flags, forwards }] of found.help) {
    if (path === "<command>") continue;
    if (Object.hasOwn(classes.internal, path)) {
      const own = classes.internal[path]?.flags ?? [];
      for (const flag of flags) {
        if (!own.includes(flag))
          problems.push(`${CLASSES}: internal "${path}" lacks its help flag "${flag}"`);
      }
      continue;
    }
    const entry = entries.get(path);
    if (!found.paths.has(path)) {
      problems.push(`${MAIN}: the help prints "squeal ${path}", which is not registered`);
    } else if (entry !== undefined) {
      const listed = new Set(entry.flags.map((flag) => flag.name));
      for (const flag of [...flags].sort()) {
        if (!listed.has(flag)) {
          problems.push(`${CATALOG_FILE}: "${path}" lacks flag "${flag}", which its help prints`);
        }
      }
      if (forwards && !entry.description.includes("`--`")) {
        problems.push(
          `${CATALOG_FILE}: "${path}" forwards the command after \`--\`; its description must say so`,
        );
      }
    }
  }
  for (const path of found.paths.keys()) {
    const target = canonical(path, classes);
    if (target === path && !UNIVERSAL.includes(path) && !found.help.has(path)) {
      problems.push(
        `${MAIN}: "squeal ${path}" is registered but its help prints no usage line for it`,
      );
    }
  }
  return problems;
}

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

function literalProblems(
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
    const seen = new Set([...reach].flatMap((file) => found.literals.get(file) ?? []));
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

function dispatchProblems(found: Discovered, classes: Classes): string[] {
  const problems: string[] = [];
  for (const [file, variables] of found.dispatchers) {
    const known = classes.dispatchers[file]?.variable ?? classes.notDispatchers[file];
    if (known === undefined || !variables.every((variable) => variable === known)) {
      problems.push(
        `${file} dispatches on "${variables.join('", "')}": name it in ${CLASSES} DISPATCHERS or NOT_DISPATCHERS`,
      );
    }
  }
  for (const file of [
    ...Object.keys(classes.dispatchers),
    ...Object.keys(classes.notDispatchers),
  ]) {
    if (!found.dispatchers.has(file))
      problems.push(`${CLASSES}: ${file} no longer dispatches on a subcommand`);
  }
  return problems;
}

/**
 * Each flag a command's own or parser files read must be that command's:
 * listed on one of its paths, an internal path's flag, or classified.
 */
function ownProblems(
  catalog: readonly CatalogCommand[],
  found: Discovered,
  classes: Classes,
): string[] {
  const problems: string[] = [];
  for (const [command, files] of found.parsers) {
    if (Object.hasOwn(classes.aliases, command)) continue;
    const allowed = new Set<string>(UNIVERSAL);
    for (const alias of Object.keys(classes.aliases)) if (alias.startsWith("-")) allowed.add(alias);
    const under = (path: string) => path === command || path.startsWith(`${command} `);
    for (const entry of catalog)
      if (under(entry.name)) for (const f of entry.flags) allowed.add(f.name);
    for (const [path, internal] of Object.entries(classes.internal)) {
      if (under(path)) for (const flag of internal.flags) allowed.add(flag);
    }
    const notOwn = classes.notOwn[command] ?? {};
    for (const file of files) {
      const foreign = new Set((classes.foreign[file] ?? []).flatMap((group) => group.flags));
      const excused = new Set(notOwn[file]?.flags ?? []);
      for (const flag of found.literals.get(file) ?? []) {
        if (!allowed.has(flag) && !foreign.has(flag) && !excused.has(flag)) {
          problems.push(
            `${CATALOG_FILE}: "${command}" lacks flag "${flag}", which ${file} parses for it; add it, or classify it in ${CLASSES} NOT_OWN`,
          );
        }
      }
    }
    for (const [file, { flags }] of Object.entries(notOwn)) {
      const literals = files.includes(file) ? (found.literals.get(file) ?? []) : [];
      for (const flag of flags) {
        if (!literals.includes(flag)) {
          problems.push(`${CLASSES}: stale NOT_OWN "${flag}" of ${file} for "${command}"`);
        }
      }
    }
  }
  for (const command of Object.keys(classes.notOwn)) {
    if (!found.parsers.has(command))
      problems.push(`${CLASSES}: NOT_OWN names "${command}", which is not registered`);
  }
  return problems;
}
