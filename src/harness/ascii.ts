import { readFileSync, writeFileSync } from "node:fs";
import { isAbsolute, join } from "node:path";
import { parse, type Token, tokTypes } from "acorn";
import type { OutputFile, Plugin } from "esbuild";

/*
 * Spec 025 D20 (row 025-57): V8 keeps a script's source as a one-byte string
 * only when every character is Latin-1, and Node reads a UTF-8 file with one
 * character above 127 into a two-byte string: the 6 MB `squeal.mjs` cost
 * 11.9 MiB in every daemon for 54 bytes. esbuild's default `charset: "ascii"`
 * escapes strings, templates' cooked text and identifiers, but keeps the
 * comments it preserves and regular expression literals as written. This pass
 * escapes those two in each bundle esbuild wrote; any other character above
 * 127 (a `String.raw` text, whose escape would change its value) fails the
 * build with its place.
 */

/** `\uXXXX`, or two of them for a character outside the Basic Multilingual Plane. */
function escapeUnits(char: string): string {
  let out = "";
  for (let i = 0; i < char.length; i++) {
    out += `\\u${char.charCodeAt(i).toString(16).toUpperCase().padStart(4, "0")}`;
  }
  return out;
}

const NON_ASCII = /[\u0080-\u{10FFFF}]/u;
const NON_ASCII_ALL = /[\u0080-\u{10FFFF}]/gu;

/**
 * A regular expression literal with each character above 127 as `\uXXXX`
 * (a surrogate pair for an astral one, which `u` and `v` patterns read as one
 * code point and others as the two units they already were). An identity
 * escape `\é` (only legal without `u`) loses its backslash: `\é` and `é` match
 * the same.
 */
export function escapeRegExp(literal: string): string {
  let out = "";
  for (const char of literal) {
    if (!NON_ASCII.test(char)) {
      out += char;
      continue;
    }
    let slashes = 0;
    for (let i = out.length - 1; i >= 0 && out[i] === "\\"; i--) slashes++;
    if (slashes % 2 === 1) out = out.slice(0, -1);
    out += escapeUnits(char);
  }
  return out;
}

/** A comment's text with each character above 127 as `\uXXXX`, which a comment does not read. */
function escapeComment(text: string): string {
  return text.replace(NON_ASCII_ALL, escapeUnits);
}

/**
 * `code`, an ES module esbuild emitted, holding only ASCII: comments and
 * regular expression literals escaped. Throws naming the line of any other
 * character above 127. Code that is ASCII already is returned as it is.
 */
export function asciiOnly(code: string, name = "bundle"): string {
  if (!NON_ASCII.test(code)) return code;
  const edits: { start: number; end: number; text: string }[] = [];
  const onComment = (_block: boolean, text: string, start: number, end: number): void => {
    if (NON_ASCII.test(text)) {
      const raw = code.slice(start, end);
      edits.push({ start, end, text: escapeComment(raw) });
    }
  };
  const onToken = (token: Token): void => {
    if (token.type !== tokTypes.regexp) return;
    const raw = code.slice(token.start, token.end);
    if (NON_ASCII.test(raw))
      edits.push({ start: token.start, end: token.end, text: escapeRegExp(raw) });
  };
  parse(code, {
    ecmaVersion: "latest",
    sourceType: "module",
    allowHashBang: true,
    onComment,
    onToken,
  });
  edits.sort((a, b) => a.start - b.start);
  let out = "";
  let at = 0;
  for (const edit of edits) {
    out += code.slice(at, edit.start) + edit.text;
    at = edit.end;
  }
  out += code.slice(at);
  const left = NON_ASCII.exec(out);
  if (left !== null) {
    const line = out.slice(0, left.index).split("\n").length;
    throw new Error(
      `${name}:${line}: U+${left[0].codePointAt(0)?.toString(16).toUpperCase()} outside a comment or regular expression; escape it in the source`,
    );
  }
  return out;
}

const BUNDLE = /\.(mjs|js)$/;

/**
 * The esbuild plugin that runs `asciiOnly` over every JavaScript output:
 * the files written to disk, or `outputFiles` under `write: false`.
 */
export function asciiPlugin(): Plugin {
  return {
    name: "squeal-ascii",
    setup(build) {
      const cwd = build.initialOptions.absWorkingDir ?? process.cwd();
      build.onEnd((result) => {
        if (result.errors.length > 0) return;
        if (result.outputFiles !== undefined) {
          result.outputFiles = result.outputFiles.map((file) => asciiFile(file));
          return;
        }
        for (const path of Object.keys(result.metafile?.outputs ?? {})) {
          if (!BUNDLE.test(path)) continue;
          const absolute = isAbsolute(path) ? path : join(cwd, path);
          const code = readFileSync(absolute, "utf8");
          const ascii = asciiOnly(code, path);
          if (ascii !== code) writeFileSync(absolute, ascii);
        }
      });
    },
  };
}

/** `file` with ASCII contents; the same object when it is not a bundle or already ASCII. */
function asciiFile(file: OutputFile): OutputFile {
  if (!BUNDLE.test(file.path)) return file;
  const text = file.text;
  const ascii = asciiOnly(text, file.path);
  if (ascii === text) return file;
  const contents = Buffer.from(ascii, "utf8");
  return { path: file.path, contents, hash: file.hash, text: ascii };
}
