/**
 * Row 005-167 (spec 005 D6): what the CLI registers, read from its source and
 * its real help without running a command. Pure text functions; the test
 * files pass in `src/cli`'s files and `main`'s printed help.
 */

/** One CLI source file: its repository path (`src/cli/run.ts`) and text. */
export interface SourceFile {
  readonly path: string;
  readonly text: string;
}

/**
 * The keys of `main.ts`'s `COMMANDS` object, in order. Throws when the
 * object is not found or holds a key form this reader does not take (a
 * spread or a computed key), so discovery fails closed.
 */
export function registeredCommands(mainText: string): string[] {
  const block = /\nconst COMMANDS\b[^=]*=\s*\{\n([\s\S]*?)\n\};\n/.exec(mainText)?.[1];
  if (block === undefined) throw new Error("src/cli/main.ts: no `const COMMANDS = {...};` block");
  const keys: string[] = [];
  for (const line of block.split("\n")) {
    if (!/^ {2}\S/.test(line) || line.trimStart().startsWith("//")) continue;
    const key = /^ {2}(?:"([a-z][a-z0-9-]*)"|([a-z][A-Za-z0-9]*))(?::|,)/.exec(line);
    if (key === null) throw new Error(`src/cli/main.ts COMMANDS: unreadable entry ${line.trim()}`);
    keys.push(key[1] ?? key[2] ?? "");
  }
  return keys;
}

/**
 * The words a dispatcher compares its subcommand variable with:
 * `sub === "export"`, `action !== "ensure"`, or a constant such as
 * `sub === ENDPOINTS_CHILD`, resolved through `constants`. Throws on a
 * constant it cannot resolve.
 */
export function subcommandWords(
  text: string,
  variable: string,
  constants: ReadonlyMap<string, string>,
): string[] {
  const words = new Set<string>();
  const compare = new RegExp(
    `\\b${variable} [!=]== (?:"(-{0,2}[a-z][a-z0-9-]*)"|([A-Z][A-Z0-9_]*))`,
    "g",
  );
  for (const match of text.matchAll(compare)) {
    const name = match[2];
    const word = match[1] ?? (name === undefined ? undefined : constants.get(name));
    if (word === undefined) throw new Error(`unresolved subcommand constant ${name}`);
    words.add(word);
  }
  return [...words];
}

/** `export const NAME = "value";` in each file, for `subcommandWords`. */
export function stringConstants(files: readonly SourceFile[]): Map<string, string> {
  const constants = new Map<string, string>();
  for (const { text } of files) {
    for (const m of text.matchAll(/\bconst ([A-Z][A-Z0-9_]*) = "([^"]*)";/g)) {
      constants.set(m[1] ?? "", m[2] ?? "");
    }
  }
  return constants;
}

/**
 * The variables a file destructures a subcommand into: `const [sub, ...rest] = args;`.
 * A file holding one is a dispatcher the classification must name.
 */
export function dispatchVariables(text: string): string[] {
  return [...text.matchAll(/\bconst \[(\w+), \.\.\.\w+\] = args;/g)].map((m) => m[1] ?? "");
}

const FLAG_LITERAL = /(["'`])(--?[a-zA-Z][a-zA-Z0-9-]*)=?\1/g;

/** The text without block comments and `//` comments, which name flags without reading them. */
export function code(text: string): string {
  return text.replace(/\/\*[\s\S]*?\*\//g, "").replace(/(^|\s)\/\/[^\n]*/g, "$1");
}

/**
 * Every string literal in the text that is a flag: `"--json"`, `"--at="`
 * (read as `--at`), `"-z"`. A flag built at run time (`"--" + name`) is not
 * seen; `helpFlagsUnseen` names any help flag this misses.
 */
export function flagLiterals(text: string): string[] {
  const flags = new Set<string>();
  for (const m of code(text).matchAll(FLAG_LITERAL)) flags.add(m[2] ?? "");
  return [...flags].sort();
}

/**
 * The relative modules a file imports for values, `import type` left out,
 * resolved to repository paths (`src/cli/x.ts`).
 */
export function valueImports(file: SourceFile): string[] {
  const dir = file.path.slice(0, file.path.lastIndexOf("/"));
  const paths: string[] = [];
  for (const m of file.text.matchAll(/^import (?!type )[^;]*?from "(\.{1,2}\/[^"]+)\.js";/gm)) {
    paths.push(`${joinPath(dir, m[1] ?? "")}.ts`);
  }
  return paths;
}

function joinPath(dir: string, relative: string): string {
  const parts = dir.split("/");
  for (const part of relative.split("/")) {
    if (part === "..") parts.pop();
    else if (part !== ".") parts.push(part);
  }
  return parts.join("/");
}

/**
 * The files of `files` reachable from `entry` through value imports, `entry`
 * included. `main.ts` is the dispatcher every command's type import names,
 * so it is never followed.
 */
export function closure(entry: string, files: ReadonlyMap<string, SourceFile>): Set<string> {
  const seen = new Set<string>();
  const todo = [entry];
  while (todo.length > 0) {
    const path = todo.pop() as string;
    const file = files.get(path);
    if (seen.has(path) || file === undefined) continue;
    seen.add(path);
    for (const next of valueImports(file)) if (!next.endsWith("src/cli/main.ts")) todo.push(next);
  }
  return seen;
}

/** `main.ts`'s named imports from `src/cli`, by local name. */
function mainImports(mainText: string): Map<string, string> {
  const imports = new Map<string, string>();
  for (const m of mainText.matchAll(/^import \{([^}]*)\} from "(\.\/[^"]+)\.js";/gm)) {
    for (const name of (m[1] ?? "").split(",")) {
      const local = name.trim().replace(/^type /, "");
      if (local !== "") imports.set(local, `src/cli/${(m[2] ?? "").slice(2)}.ts`);
    }
  }
  return imports;
}

/** Each `COMMANDS` entry's value text: what it calls, or its key when it names a function. */
function commandValues(mainText: string): Map<string, string> {
  const block = /\nconst COMMANDS\b[^=]*=\s*\{\n([\s\S]*?)\n\};\n/.exec(mainText)?.[1] ?? "";
  const values = new Map<string, string>();
  for (const m of block.matchAll(/^ {2}"?([a-z][A-Za-z0-9-]*)"?(?:: ([\s\S]*?))?,$/gm)) {
    values.set(m[1] ?? "", m[2] ?? m[1] ?? "");
  }
  return values;
}

/**
 * The module each `COMMANDS` entry dispatches to, from `main.ts`'s imports:
 * the functions its value calls or names. An entry handled by a function
 * of `main.ts` itself (`status`, `why`) follows that function's calls.
 */
export function commandEntries(mainText: string): Map<string, string[]> {
  const imports = mainImports(mainText);
  const entries = new Map<string, string[]>();
  for (const [key, value] of commandValues(mainText)) {
    entries.set(key, [...new Set(calledIn(value, mainText, imports, new Set()))].sort());
  }
  return entries;
}

function calledIn(
  value: string,
  mainText: string,
  imports: ReadonlyMap<string, string>,
  visited: Set<string>,
): string[] {
  const modules: string[] = [];
  for (const m of code(value).matchAll(/\b([a-zA-Z][A-Za-z0-9]*)\b/g)) {
    const name = m[1] ?? "";
    const imported = imports.get(name);
    if (imported !== undefined) modules.push(imported);
    else if (!visited.has(name)) {
      const body = functionBody(mainText, name);
      if (body !== null) {
        visited.add(name);
        modules.push(...calledIn(body, mainText, imports, visited));
      }
    }
  }
  return modules;
}

/** The file `name` is imported from in `file`, or `null`. */
export function importedFrom(file: SourceFile, name: string): string | null {
  for (const m of file.text.matchAll(
    /^(?:import|export) \{([^}]*)\} from "(\.{1,2}\/[^"]+)\.js";/gm,
  )) {
    const names = (m[1] ?? "").split(",").map((n) => n.trim().replace(/^type /, ""));
    if (names.includes(name)) {
      const dir = file.path.slice(0, file.path.lastIndexOf("/"));
      return `${joinPath(dir, m[2] ?? "")}.ts`;
    }
  }
  return null;
}

/** The file that defines `name`, following re-exports from `start`; `null` outside `files`. */
export function definingFile(
  start: string,
  name: string,
  files: ReadonlyMap<string, SourceFile>,
): string | null {
  let path: string | null = start;
  for (let hops = 0; path !== null && hops < 4; hops++) {
    const file = files.get(path);
    if (file === undefined) return null;
    if (new RegExp(`\\bfunction ${name}\\(`).test(file.text)) return path;
    path = importedFrom(file, name);
  }
  return null;
}

const PARSER_CALL = /\b((?:take|parse)[A-Z][A-Za-z0-9]*)\(/g;

/**
 * The files whose flags are a command's own: each module its `COMMANDS`
 * value names directly, and each file defining a `take*` or `parse*`
 * function those modules or `main.ts`'s own handlers call. A shared parser
 * such as `takeSetupFlags` is in every caller's set, so a flag it takes
 * must be listed for each (`init --exclude`, row 005-71).
 */
export function parserFiles(
  mainText: string,
  files: ReadonlyMap<string, SourceFile>,
): Map<string, string[]> {
  const imports = mainImports(mainText);
  const result = new Map<string, string[]>();
  for (const [key, value] of commandValues(mainText)) {
    const own = new Set<string>();
    const places: { readonly path: string; readonly text: string }[] = [];
    const bodies = [value];
    const visited = new Set<string>();
    while (bodies.length > 0) {
      const text = bodies.pop() as string;
      places.push({ path: "src/cli/main.ts", text });
      for (const m of code(text).matchAll(/\b([a-zA-Z][A-Za-z0-9]*)\b/g)) {
        const name = m[1] ?? "";
        const imported = imports.get(name);
        if (imported !== undefined && text === value) own.add(imported);
        const body =
          imported === undefined && !visited.has(name) ? functionBody(mainText, name) : null;
        if (body !== null) {
          visited.add(name);
          bodies.push(body);
        }
      }
    }
    for (const path of own) {
      const file = files.get(path);
      if (file !== undefined) places.push(file);
    }
    const parsers = new Set<string>(own);
    for (const place of places) {
      for (const m of code(place.text).matchAll(PARSER_CALL)) {
        const name = m[1] ?? "";
        const from =
          place.path === "src/cli/main.ts"
            ? (imports.get(name) ?? null)
            : importedFrom(place as SourceFile, name);
        const defined = from === null ? null : definingFile(from, name, files);
        if (defined !== null) parsers.add(defined);
      }
    }
    result.set(key, [...parsers].sort());
  }
  return result;
}

/** The text of `function name(...) {...}` in `main.ts`, up to the next top-level `}`. */
export function functionBody(text: string, name: string): string | null {
  // Overload signatures end in `;`; the implementation's signature in `{`.
  const start = text.search(new RegExp(`\\n(?:export )?function ${name}\\([^)]*\\)[^{;]*\\{`));
  if (start === -1) return null;
  const end = text.indexOf("\n}\n", start);
  return text.slice(start, end === -1 ? undefined : end);
}

/** One usage line of the help: the command path and the flags its usage names. */
export interface HelpUsage {
  /** `status`, `ci proof`, `--help`; `<command>` for the per-command help form. */
  readonly path: string;
  readonly flags: readonly string[];
  /** The usage passes a command after `--` on unchanged (`hold`, `exec`, `ci record`). */
  readonly forwards: boolean;
}

/**
 * The usage lines of a help text in `main`'s layout (`  squeal ...`, usage
 * continued on lines indented less than the 32-column description) or
 * `SETUP_USAGE`'s (`Usage: squeal ...`). Flags in descriptions are not
 * usage: `ci record`'s describes Node's `--test-reporter`.
 */
export function helpUsages(help: string): HelpUsage[] {
  const usages: { path: string; flags: Set<string>; forwards: boolean }[] = [];
  let current: { path: string; flags: Set<string>; forwards: boolean } | null = null;
  for (const raw of help.split("\n")) {
    const line = raw.replace(/^Usage: /, "");
    const indent = /^ */.exec(line)?.[0].length ?? 0;
    const usage = line.trim().split(/\s{2,}/)[0] ?? "";
    if (indent < 32 && usage.startsWith("squeal ")) {
      const words = usage.slice("squeal ".length).split(" ");
      const path: string[] = [];
      for (const word of words) {
        if (path.length > 0 && /^[-[<]/.test(word)) break;
        path.push(word);
        if (word.startsWith("-") || word.startsWith("<")) break;
      }
      current = { path: path.join(" "), flags: new Set(), forwards: false };
      usages.push(current);
      addFlags(current, usage.slice("squeal ".length + path.join(" ").length));
    } else if (current !== null && indent > 0 && indent < 32 && /^[[-]/.test(usage)) {
      addFlags(current, usage);
    } else if (indent < 32) current = null;
  }
  return usages.map(({ path, flags, forwards }) => ({ path, flags: [...flags].sort(), forwards }));
}

function addFlags(into: { flags: Set<string>; forwards: boolean }, usage: string): void {
  for (const m of usage.matchAll(/(?<![\w-])(--?[a-zA-Z][a-zA-Z0-9-]*)/g))
    into.flags.add(m[1] ?? "");
  if (/(?:^| )-- </.test(usage)) into.forwards = true;
}
