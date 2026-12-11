import type { ExportedTestPatterns } from "../store/transfer-bundle.js";
import type { RelativePath } from "../types/common.js";
import { globToRegExp } from "./glob.js";

/*
 * Spec 018 D36 (row 018-89): the one compiler of a project's test-file
 * patterns, shared by `squeal retry`'s unlisted-file check and `ci select`.
 * The dialect is `globToRegExp`'s (`*`, `?`, `**`, `{a,b}`, `[abc]`,
 * `[!a]`) plus the two extglob groups Vitest's default `include` uses:
 * `?(a|b)` (zero or one) and `@(a|b)` (exactly one), with `[^a]` read as
 * `[!a]`. Anything else a runner's glob library reads differently
 * (`*(..)`, `+(..)`, `!(..)`, a bare `(`, `)` or `|`, a backslash, POSIX
 * classes, `{1..3}` ranges, a `..` segment, an absolute or negated glob)
 * is unsupported, never approximated.
 *
 * A pattern matches a file path relative to `cwd`. An `exclude` pattern
 * removes the files it matches; a runner whose excludes also remove every
 * file below a matched directory (Vitest's tinyglobby) records `p/**` beside
 * `p` (`vitestExcludes`). `dot: false`: no wildcard matches a `.` that
 * starts a segment; only a literal `.` does.
 */

/** Whether a repository-relative path is a test file by the patterns. */
export type TestFileMatcher = (path: RelativePath) => boolean;

/** Why the compiler cannot read a pattern as the runner does. */
export interface UnsupportedPatterns {
  readonly unsupported: string;
}

/** The most alternatives one glob may expand to under `dot: false`. */
const MAX_EXPANSION = 1024;

/** The matcher of `patterns`, or why it cannot be compiled identically. */
export function compileTestPatterns(
  patterns: ExportedTestPatterns,
): TestFileMatcher | UnsupportedPatterns {
  if (patterns.unsupported === true) return { unsupported: "the runner marked them unsupported" };
  const dot = patterns.dot ?? true;
  const include: ((path: string) => boolean)[] = [];
  const exclude: ((path: string) => boolean)[] = [];
  for (const [globs, into] of [
    [patterns.include, include],
    [patterns.exclude ?? [], exclude],
  ] as const) {
    for (const glob of globs) {
      const compiled = compileTestGlob(glob, dot);
      if (typeof compiled !== "function") return compiled;
      into.push(compiled);
    }
  }
  const cwd = trimCwd(patterns.cwd ?? "");
  return (path) => {
    const from = cwd === "" ? path : path.startsWith(`${cwd}/`) ? path.slice(cwd.length + 1) : null;
    if (from === null || from === "") return false;
    return include.some((match) => match(from)) && !exclude.some((match) => match(from));
  };
}

/** One pattern as a predicate over a path relative to its `cwd`, or why it is unsupported. */
export function compileTestGlob(
  glob: string,
  dot: boolean,
): ((path: string) => boolean) | UnsupportedPatterns {
  const refused = refusal(glob);
  if (refused !== null) return { unsupported: `${JSON.stringify(glob)}: ${refused}` };
  const converted = convertExtglobs(glob);
  if (typeof converted !== "string") {
    return { unsupported: `${JSON.stringify(glob)}: ${converted.unsupported}` };
  }
  try {
    if (dot) {
      const pattern = globToRegExp(converted);
      return (path) => pattern.test(path);
    }
    const alternatives = expandBraces(stripDot(converted));
    if (alternatives === null) {
      return { unsupported: `${JSON.stringify(glob)}: more than ${MAX_EXPANSION} alternatives` };
    }
    const pattern = new RegExp(`^(?:${alternatives.map(withoutDotfiles).join("|")})$`, "s");
    return (path) => pattern.test(path);
  } catch (error) {
    return { unsupported: error instanceof Error ? error.message : String(error) };
  }
}

/**
 * Whether the compiler reads `glob` as `createInputMatcher` does: no
 * extglob group, bare parenthesis, bar, backslash or `[^`, which the two
 * read differently. A runner that matches with `createInputMatcher` (Squeal's
 * node:test adapter) marks its patterns unsupported otherwise.
 */
export function readsAsInputGlob(glob: string): boolean {
  return !/[()|\\]|\[\^/.test(glob);
}

/**
 * Vitest's excludes as the compiler reads them: tinyglobby skips a whole
 * directory an exclude matches, so each `p` also stands as `p/**`; `p/`
 * matches directories only.
 */
export function vitestExcludes(excludes: readonly string[]): string[] {
  const out: string[] = [];
  for (const glob of excludes) {
    const bare = glob.endsWith("/") ? glob.replace(/\/+$/, "") : glob;
    if (bare === "") continue;
    if (!glob.endsWith("/")) out.push(glob);
    if (!bare.endsWith("/**")) out.push(`${bare}/**`);
  }
  return [...new Set(out)];
}

function trimCwd(cwd: string): string {
  const trimmed = cwd.replace(/^\.\/+/, "").replace(/\/+$/, "");
  return trimmed === "." ? "" : trimmed;
}

const stripDot = (glob: string): string => (glob.startsWith("./") ? glob.slice(2) : glob);

/**
 * A root right after the start or an operator (`{`, `,`, `(`, `|`, `!`):
 * POSIX, backslash or drive letter, as D2's export check reads a path.
 * It may flag a glob that holds no absolute path (`[!/]`); such a glob is
 * left out, never written.
 */
const ROOT_OPERAND = /(?:^|[{,(|!])(?:[\\/]|[A-Za-z]:)/;

/**
 * Spec 018 D2 (review 0.1.786 B2): whether any operand of `glob` (the glob
 * itself, a brace or extglob alternative, the rest after a `!`) may start
 * at an absolute root. An export writes no such glob.
 */
export function holdsAbsoluteOperand(glob: string): boolean {
  return ROOT_OPERAND.test(glob);
}

/**
 * `patterns` without any glob that holds an absolute operand, marked
 * `unsupported` when one is left out, so a reader still fails closed;
 * `undefined` when `cwd` holds one (D2; review 0.1.786 B2).
 */
export function withoutAbsoluteOperands(
  patterns: ExportedTestPatterns,
): ExportedTestPatterns | undefined {
  if (patterns.cwd !== undefined && holdsAbsoluteOperand(patterns.cwd)) return undefined;
  const safe = (globs: readonly string[]) => globs.filter((glob) => !holdsAbsoluteOperand(glob));
  const include = safe(patterns.include);
  const exclude = patterns.exclude === undefined ? undefined : safe(patterns.exclude);
  const dropped =
    include.length < patterns.include.length ||
    (exclude?.length ?? 0) < (patterns.exclude?.length ?? 0);
  return {
    ...patterns,
    include,
    ...(exclude === undefined ? {} : { exclude }),
    ...(dropped ? { unsupported: true } : {}),
  };
}

/** Project-discovery globs, or `undefined` when one holds an absolute operand (D2). */
export function discoveryWithoutAbsolute(
  globs: readonly string[] | undefined,
): readonly string[] | undefined {
  return globs?.some(holdsAbsoluteOperand) === true ? undefined : globs;
}

/**
 * Review 0.1.786 B1: whether a `{...}` of `glob`, as written, has no
 * top-level comma, or does not close. Vitest's picomatch reads `{foo}` as
 * literal text, `globToRegExp` as a group of one, so such a glob is
 * unsupported. Checked before `convertExtglobs`, whose `@(a)` becomes `{a}`.
 */
function singleBrace(glob: string): boolean {
  const commas: boolean[] = [];
  for (const char of glob) {
    if (char === "{") commas.push(false);
    else if (char === "," && commas.length > 0) commas[commas.length - 1] = true;
    else if (char === "}" && commas.length > 0 && commas.pop() === false) return true;
  }
  return commas.length > 0;
}

/** Why `glob` is outside the dialect, or `null`. */
function refusal(glob: string): string | null {
  if (glob === "") return "an empty pattern";
  if (holdsAbsoluteOperand(glob)) return "an absolute operand";
  if (glob.startsWith("!")) return "a negated pattern";
  if (singleBrace(glob)) return "a brace without a comma, literal text to Vitest";
  if (glob.includes("\\")) return "a backslash escape";
  if (glob.includes("[:")) return "a POSIX character class";
  if (/[*+!]\(/.test(glob)) return "an extglob group other than ?(..) and @(..)";
  if (/\{[^{}]*\.\.[^{}]*\}/.test(glob)) return "a brace range";
  if (stripDot(glob).split("/").includes("..")) return "a `..` segment";
  return null;
}

/** `glob` with `?(a|b)` as `{,a,b}`, `@(a|b)` as `{a,b}` and `[^` as `[!`; or why not. */
function convertExtglobs(glob: string): string | UnsupportedPatterns {
  let out = "";
  let i = 0;
  while (i < glob.length) {
    const char = glob[i] as string;
    if ((char === "?" || char === "@") && glob[i + 1] === "(") {
      const end = closing(glob, i + 1);
      if (end === -1) return { unsupported: "an unclosed extglob group" };
      const inner: string[] = [];
      for (const alternative of splitBars(glob.slice(i + 2, end))) {
        const converted = convertExtglobs(alternative);
        if (typeof converted !== "string") return converted;
        inner.push(converted);
      }
      out += `{${char === "?" ? "," : ""}${inner.join(",")}}`;
      i = end + 1;
    } else if (char === "(" || char === ")" || char === "|") {
      return { unsupported: `a bare ${JSON.stringify(char)}` };
    } else if (char === "[" && glob[i + 1] === "^") {
      out += "[!";
      i += 2;
    } else {
      out += char;
      i++;
    }
  }
  return out;
}

function closing(glob: string, open: number): number {
  let depth = 0;
  for (let i = open; i < glob.length; i++) {
    if (glob[i] === "(") depth++;
    else if (glob[i] === ")" && --depth === 0) return i;
  }
  return -1;
}

function splitBars(body: string): string[] {
  const parts: string[] = [];
  let depth = 0;
  let start = 0;
  for (let i = 0; i < body.length; i++) {
    const char = body[i];
    if (char === "(" || char === "{") depth++;
    else if (char === ")" || char === "}") depth--;
    else if (char === "|" && depth === 0) {
      parts.push(body.slice(start, i));
      start = i + 1;
    }
  }
  parts.push(body.slice(start));
  return parts;
}

/** Every brace alternative of `glob`, braces gone; `null` past `MAX_EXPANSION`. */
function expandBraces(glob: string): string[] | null {
  const open = glob.indexOf("{");
  if (open === -1) return [glob];
  let depth = 0;
  let end = -1;
  for (let i = open; i < glob.length; i++) {
    if (glob[i] === "{") depth++;
    else if (glob[i] === "}" && --depth === 0) {
      end = i;
      break;
    }
  }
  if (end === -1) throw new Error(`squeal: unclosed { in test pattern: ${glob}`);
  const head = glob.slice(0, open);
  const tails = expandBraces(glob.slice(end + 1));
  if (tails === null) return null;
  const out: string[] = [];
  for (const alternative of topLevelCommas(glob.slice(open + 1, end))) {
    const inner = expandBraces(alternative);
    if (inner === null) return null;
    for (const middle of inner) {
      for (const tail of tails) {
        out.push(`${head}${middle}${tail}`);
        if (out.length > MAX_EXPANSION) return null;
      }
    }
  }
  return out;
}

function topLevelCommas(body: string): string[] {
  const parts: string[] = [];
  let depth = 0;
  let start = 0;
  for (let i = 0; i < body.length; i++) {
    if (body[i] === "{") depth++;
    else if (body[i] === "}") depth--;
    else if (body[i] === "," && depth === 0) {
      parts.push(body.slice(start, i));
      start = i + 1;
    }
  }
  parts.push(body.slice(start));
  return parts;
}

/** A segment of any name that does not start with `.`. */
const SEGMENT = "(?!\\.)[^/]+";

/**
 * The regular expression source of `glob`, braces expanded, under
 * `dot: false`: a segment's wildcards never match its leading `.`, and
 * `**` crosses no segment that starts with one.
 */
function withoutDotfiles(glob: string): string {
  const segments = glob.split("/");
  let out = "";
  segments.forEach((segment, index) => {
    const last = index === segments.length - 1;
    if (segment === "**") {
      // As `globToRegExp`: "**/" zero or more whole segments, a trailing "**" one or more.
      out += last ? `${SEGMENT}(?:/${SEGMENT})*` : `(?:${SEGMENT}/)*`;
      return;
    }
    const source = globToRegExp(segment).source.slice(1, -1);
    out += segment.startsWith(".") ? source : `(?!\\.)${source}`;
    if (!last) out += "/";
  });
  return out;
}
