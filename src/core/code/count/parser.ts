import { Language, type Node, Parser, type Tree } from "web-tree-sitter";
import { pythonParserReady, withPythonTree } from "../../../runners/python/parser.js";
import type { CodeLanguage } from "../../types/code.js";
import { loadTsxGrammar } from "./wasm.js";

let tsx: Parser | null = null;
let loading: Promise<void> | null = null;

/**
 * Loads the counter's two grammars once per process (spec 015 D4: tree-
 * sitter's start happens once per daemon). web-tree-sitter's runtime is
 * initialised once per process, by the shared Python parser in
 * `src/runners/python/` (row 016-36), which also loads the shipped Python
 * grammar: a second `Parser.init` would replace the runtime under every
 * parser already made. A load that fails is made again at the next call, so
 * a retried count can succeed (row 015-18): only the stage that failed, the
 * runtime, the Python grammar or TSX's, as the Python loader keeps the
 * stages it made (review 0.1.293 B3).
 */
export function counterReady(): Promise<void> {
  loading ??= (async () => {
    await pythonParserReady();
    const language = await Language.load(loadTsxGrammar());
    const created = new Parser();
    created.setLanguage(language);
    tsx = created;
  })().catch((error: unknown) => {
    loading = null;
    throw error;
  });
  return loading;
}

/** Runs `fn` over the parse of `text` in `language`, freeing the tree after. */
export function withCodeTree<T>(language: CodeLanguage, text: string, fn: (root: Node) => T): T {
  if (language === "python") return withPythonTree(text, fn);
  if (tsx === null) throw new Error("code counter: the TSX grammar is not loaded yet");
  const tree = parseTsx(tsx, text);
  try {
    return fn(tree.rootNode);
  } finally {
    tree.delete();
  }
}

/** `import("x")` with one plain string: no line break, backslash, `$` or backtick in it. */
const IMPORT_LITERAL = /import[ \t]*\([ \t]*('[^'\n\\$\x60]*'|"[^"\n\\$\x60]*")[ \t]*\)/g;

/**
 * A backslash and the character after it. The group holds the `x` or `u` of
 * an escape with no valid digits after it. `\\` is one pair, so the `x` of
 * `\\x` starts no escape.
 */
const ESCAPE = /\\(?:(x(?![0-9a-fA-F]{2})|u(?![0-9a-fA-F]{4}|\{[0-9a-fA-F]+\}))|[\s\S])/g;

/**
 * A word tree-sitter-tsx 0.23.2 reads after `<` as the keyword that starts a
 * type, though each is a valid identifier (row 015-131). The group holds it.
 */
const TYPE_WORD = /<[ \t\r\n]*(unique|keyof|infer|abstract|never|unknown|readonly)(?![\w$])/g;

/** The white space at `lastIndex`. */
const SPACE = /\s*/y;

/** A parse input and its tree. */
interface Parse {
  readonly input: string;
  readonly tree: Tree;
}

/**
 * The tree of what the file means, from text tree-sitter-tsx 0.23.2 parses
 * as the file means, each change the same length, so every range stays
 * (`README.md`, "Gaps of 0.23.2"). Names and body hashes are read from the
 * file's own text. A further parse is made only for a file with a rewrite,
 * or with a parse error and an escape to try.
 */
function parseTsx(parser: Parser, text: string): Tree {
  // tree-sitter reads a NUL as the end of the input, but JS allows a raw one in a string, a
  // template or a comment. Python never holds one (CPython refuses it).
  const input = text.replaceAll("\0", " ");
  const parsed: Parse = { input, tree: parser.parse(input) as Tree };
  return withTypeWords(parser, withTypeImports(parser, withTaggedEscapes(parser, parsed))).tree;
}

/**
 * A tagged template may hold `\x` or `\u` with no valid digits (ES2018), as
 * in String.raw`got "\x"`, but the grammar reads every such escape as an
 * error (row 020-12). Each one is parsed as `\_`. A rewrite is kept only
 * where the new parse reads it as an escape of a tagged template, so the
 * same escape in a string, an untagged template, a comment or a regular
 * expression stays as written.
 */
function withTaggedEscapes(parser: Parser, parsed: Parse): Parse {
  const { input, tree } = parsed;
  if (!tree.rootNode.hasError) return parsed;
  const escapes = [...input.matchAll(ESCAPE)].flatMap((m) => (m[1] === undefined ? [] : [m.index]));
  if (escapes.length === 0) return parsed;
  const tried = parser.parse(underscored(input, escapes)) as Tree;
  const tagged = escapes.filter((at) => isTaggedEscape(tried.rootNode, at));
  if (tagged.length === 0) {
    tried.delete();
    return parsed;
  }
  tree.delete();
  const rewritten = underscored(input, tagged);
  if (tagged.length === escapes.length) return { input: rewritten, tree: tried };
  tried.delete();
  return { input: rewritten, tree: parser.parse(rewritten) as Tree };
}

/** `input` with `_` in place of the character after each backslash at `escapes`. */
function underscored(input: string, escapes: readonly number[]): string {
  let out = "";
  let from = 0;
  for (const at of escapes) {
    out += `${input.slice(from, at + 1)}_`;
    from = at + 2;
  }
  return out + input.slice(from);
}

/** Whether the parse reads the two characters at `at` as one escape of a tagged template. */
function isTaggedEscape(root: Node, at: number): boolean {
  if (!spans(root, "escape_sequence", at, at + 2)) return false;
  const template = root.descendantForIndex(at, at + 2)?.parent;
  const call = template?.parent;
  return (
    template?.type === "template_string" &&
    call?.type === "call_expression" &&
    call.childForFieldName("arguments")?.equals(template) === true
  );
}

/**
 * It reads `f<typeof import("x")>()` and `f<import("x").T>()` as comparisons
 * (row 015-29), and `import("x").T` before `[]`, `<…>` or `["k"]`, or after
 * `keyof`, as an error (row 020-14). An identifier of underscores in place
 * of each `import(…)` makes it a type in every position. The same in code,
 * as in `await import("x")`, holds no function and no decision point either
 * way, and `calleeName` reads `then` from `import("x").then(cb)` either way.
 * An error can hide a later `import(…)` in what it reads as JSX text, so the
 * new parse is read again until it shows no further one.
 */
function withTypeImports(parser: Parser, parsed: Parse): Parse {
  if (!parsed.input.includes("import")) return parsed;
  let current = parsed;
  for (;;) {
    const { input, tree } = current;
    let changed = false;
    const rewritten = input.replace(
      IMPORT_LITERAL,
      (match: string, literal: string, at: number) => {
        if (!isImportSyntax(tree.rootNode, match, literal, at)) return match;
        changed = true;
        return "_".repeat(match.length);
      },
    );
    if (!changed) return current;
    tree.delete();
    current = { input: rewritten, tree: parser.parse(rewritten) as Tree };
  }
}

/**
 * After `<` the grammar reads `unique`, `keyof`, `infer`, `abstract`,
 * `never` and `unknown` as type keywords, and `readonly` before `[`, `(` or
 * a template, even where `<` is a comparison, as in `size < unique.length`
 * (row 015-131). Each such word the current parse misreads is parsed as an
 * identifier of underscores; a rewrite is kept only where the new parse
 * reads it as an identifier outside any error. So the same word
 * in a type, a string or a comment, or where the grammar reads it with no
 * error, stays as written. An error can hide a later word, so the new parse
 * is read again until it shows no further one.
 */
function withTypeWords(parser: Parser, parsed: Parse): Parse {
  let current = parsed;
  for (;;) {
    const { input, tree } = current;
    if (!tree.rootNode.hasError) return current;
    const words = [...input.matchAll(TYPE_WORD)].flatMap((m) => {
      const word = m[1] ?? "";
      const at = m.index + m[0].length - word.length;
      const end = at + word.length;
      return isMisread(tree.rootNode, input, at, end) ? [{ at, end }] : [];
    });
    if (words.length === 0) return current;
    const tried = parser.parse(blanked(input, words)) as Tree;
    const kept = words.filter(
      ({ at, end }) =>
        spans(tried.rootNode, "identifier", at, end) && !misread(tried.rootNode, at, end),
    );
    if (kept.length === 0) {
      tried.delete();
      return current;
    }
    tree.delete();
    const rewritten = blanked(input, kept);
    if (kept.length === words.length) current = { input: rewritten, tree: tried };
    else {
      tried.delete();
      current = { input: rewritten, tree: parser.parse(rewritten) as Tree };
    }
  }
}

/** `input` with underscores over each range of `words`. */
function blanked(input: string, words: readonly { at: number; end: number }[]): string {
  let out = "";
  let from = 0;
  for (const { at, end } of words) {
    out += input.slice(from, at) + "_".repeat(end - at);
    from = end;
  }
  return out + input.slice(from);
}

/**
 * Whether the parse misreads the word at `[start, end)`: in an error, in
 * type arguments it closes with a missing `>`, as in `a < keyof[0]`, or as
 * an identifier with an error from the next character on, as in
 * `a < readonly()`.
 */
function isMisread(root: Node, input: string, start: number, end: number): boolean {
  if (misread(root, start, end)) return true;
  SPACE.lastIndex = end;
  const next = end + (SPACE.exec(input)?.[0].length ?? 0);
  return spans(root, "identifier", start, end) && misread(root, next, next + 1);
}

/**
 * Whether the parse reads `[start, end)` in an `ERROR`, or in type
 * arguments with an error or a missing node in them.
 */
function misread(root: Node, start: number, end: number): boolean {
  for (let node = root.descendantForIndex(start, end); node !== null; node = node.parent) {
    if (node.type === "ERROR" || (node.type === "type_arguments" && node.hasError)) return true;
  }
  return false;
}

/**
 * Whether the current parse reads a match at `at` as an `import` keyword and
 * one string, the match's own literal. A match can start inside a string, a
 * comment, a template or a regular expression and end inside another: its
 * underscores would erase the code between them (review 0.1.295 B1).
 */
function isImportSyntax(root: Node, match: string, literal: string, at: number): boolean {
  const from = at + match.indexOf(literal);
  return (
    spans(root, "import", at, at + "import".length) &&
    spans(root, "string", from, from + literal.length)
  );
}

/** Whether the smallest node over `[start, end)` is a `type` node with exactly that range. */
function spans(root: Node, type: string, start: number, end: number): boolean {
  const node = root.descendantForIndex(start, end);
  return node?.type === type && node.startIndex === start && node.endIndex === end;
}
