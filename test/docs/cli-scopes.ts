/**
 * Row 005-172 (005-167 review B1): the code that serves each subcommand
 * path, so its flags are checked against that path alone, not the union of
 * its siblings'. A path's scope is the `if` on the dispatcher's variable
 * that chooses it (for `sub !== "x"`, the rest of the function after that
 * `if`), the dispatcher file's own functions that code calls, the modules
 * of the functions it calls by name, and the files defining each
 * `take*`/`parse*` function any of those call. Fails closed: a path chosen
 * outside an `if`, or a handler whose module is not read, throws.
 */
import {
  code,
  definingFile,
  flagLiterals,
  importedFrom,
  type SourceFile,
} from "./cli-discovery.js";

/** What serves one subcommand path. */
export interface PathScope {
  /** The dispatcher file and the flag literals its serving code reads. */
  readonly inline: { readonly file: string; readonly flags: readonly string[] };
  /** The handler modules and parser files: each literal in them is this path's flag. */
  readonly own: readonly string[];
  /**
   * Each CLI file defining a function the serving code calls, `own`
   * included: where a listed flag may live. Not their imports, which for
   * `ci export` reach every status module through `export.ts`.
   */
  readonly reach: readonly string[];
}

const PARSER = /^(?:take|parse)[A-Z]/;
const CALL = /(?<![.\w$])([A-Za-z_$][\w$]*)\(/g;
const CLOSER: Readonly<Record<string, string>> = { "(": ")", "{": "}", "[": "]" };

/** The index after the string literal starting at `at`, `${...}` parts skipped whole. */
function afterString(text: string, at: number): number {
  const quote = text[at];
  for (let i = at + 1; i < text.length; i++) {
    if (text[i] === "\\") i++;
    else if (text[i] === quote) return i + 1;
    else if (quote === "`" && text.startsWith("${", i)) {
      i = matching(text, i + 1);
      if (i < 0) return -1;
    }
  }
  return -1;
}

/** The index of the bracket closing the one at `open`; -1 when the text ends first. */
function matching(text: string, open: number): number {
  const stack: string[] = [];
  for (let i = open; i < text.length; i++) {
    const c = text[i] as string;
    if (c === '"' || c === "'" || c === "`") {
      const end = afterString(text, i);
      if (end === -1) return -1;
      i = end - 1;
    } else if (CLOSER[c] !== undefined) stack.push(CLOSER[c] as string);
    else if (c === stack[stack.length - 1]) {
      stack.pop();
      if (stack.length === 0) return i;
    }
  }
  return -1;
}

/** The `if` whose condition holds `at`: its start, condition end and statement end. */
function enclosingIf(
  text: string,
  at: number,
): { start: number; condEnd: number; end: number } | null {
  let start = text.lastIndexOf("if (", at);
  while (start > 0 && /[\w$]/.test(text[start - 1] ?? ""))
    start = text.lastIndexOf("if (", start - 1);
  if (start === -1) return null;
  const open = text.indexOf("(", start);
  const condEnd = matching(text, open);
  if (condEnd < at) return null;
  let next = condEnd + 1;
  while (/\s/.test(text[next] ?? "")) next++;
  const end = text[next] === "{" ? matching(text, next) : statementEnd(text, next);
  return end === -1 ? null : { start, condEnd, end: end + 1 };
}

/** The `;` ending the statement at `from`, outside brackets and strings. */
function statementEnd(text: string, from: number): number {
  for (let i = from; i < text.length; i++) {
    const c = text[i] as string;
    if (c === ";") return i;
    if (c === '"' || c === "'" || c === "`" || CLOSER[c] !== undefined) {
      const end = c in CLOSER ? matching(text, i) : afterString(text, i) - 1;
      if (end < 0) return -1;
      i = end;
    }
  }
  return -1;
}

/** The top-level declaration of `name` (a function or a `const`), to the next top-level line. */
function declaration(text: string, name: string): string | null {
  const id = name.replaceAll("$", "\\$");
  const head = new RegExp(`^(?:export )?(?:(?:async )?function\\*? |const |let )${id}\\b`, "m");
  const start = text.search(head);
  if (start === -1) return null;
  const next = /\n(?=[^\s})\]])/g;
  next.lastIndex = start + 1;
  const end = next.exec(text)?.index ?? text.length;
  return text.slice(start, end);
}

/** The text after an `if` ending at `ifEnd` to the end of its function. */
function restOfFunction(text: string, ifEnd: number): string {
  const close = text.indexOf("\n}", ifEnd);
  return text.slice(ifEnd, close === -1 ? undefined : close);
}

/**
 * The scope of each path `command word` a dispatcher file chooses by
 * comparing `variable` with a word (`constants` resolves `ENDPOINTS_CHILD`).
 */
export function pathScopes(
  file: SourceFile,
  command: string,
  variable: string,
  constants: ReadonlyMap<string, string>,
  files: ReadonlyMap<string, SourceFile>,
): Map<string, PathScope> {
  const text = code(file.text);
  const texts = new Map<string, string[]>();
  const compare = new RegExp(
    `\\b${variable} ([!=])== (?:"(-{0,2}[a-z][a-z0-9-]*)"|([A-Z][A-Z0-9_]*))`,
    "g",
  );
  for (const m of text.matchAll(compare)) {
    const word = m[2] ?? constants.get(m[3] ?? "");
    if (word === undefined) throw new Error(`unresolved subcommand constant ${m[3]}`);
    const path = `${command} ${word}`;
    const at = enclosingIf(text, m.index);
    if (at === null) {
      throw new Error(
        `${file.path}: "${path}" is chosen outside an \`if\` on ${variable}, so the check cannot tell which code serves it`,
      );
    }
    const served =
      m[1] === "="
        ? text.slice(at.start, at.end)
        : text.slice(at.start, at.condEnd + 1) + restOfFunction(text, at.end);
    texts.set(path, [...(texts.get(path) ?? []), served]);
  }
  const scopes = new Map<string, PathScope>();
  for (const [path, served] of texts) scopes.set(path, scopeOf(path, file, text, served, files));
  return scopes;
}

function scopeOf(
  path: string,
  file: SourceFile,
  text: string,
  served: readonly string[],
  files: ReadonlyMap<string, SourceFile>,
): PathScope {
  const places = [...served];
  const own = new Set<string>();
  const calls = new Set<string>();
  const followed = new Set<string>();
  const resolve = (name: string, from: SourceFile): string | null => {
    const module = importedFrom(from, name);
    if (module === null || !module.startsWith("src/cli/")) return null;
    const defined = definingFile(module, name, files);
    if (defined === null) {
      throw new Error(
        `${file.path}: "${path}" calls ${name} from ${module}, where the check reads no \`function ${name}\``,
      );
    }
    return defined;
  };
  for (let i = 0; i < places.length; i++) {
    const place = places[i] as string;
    for (const m of place.matchAll(CALL)) {
      const name = m[1] ?? "";
      if (followed.has(name)) continue;
      const local = declaration(text, name);
      if (local !== null) {
        followed.add(name);
        places.push(local);
        continue;
      }
      const defined = resolve(name, file);
      if (defined === null) continue;
      calls.add(defined);
      if (i < served.length || PARSER.test(name)) own.add(defined);
    }
  }
  for (const handler of [...own]) {
    const source = files.get(handler) as SourceFile;
    for (const m of code(source.text).matchAll(CALL)) {
      const name = m[1] ?? "";
      if (!PARSER.test(name)) continue;
      const defined = resolve(name, source);
      if (defined === null) continue;
      own.add(defined);
      calls.add(defined);
    }
  }
  const flags = [...new Set(places.flatMap((place) => flagLiterals(place)))].sort();
  return { inline: { file: file.path, flags }, own: [...own].sort(), reach: [...calls].sort() };
}
