import { readFile } from "node:fs/promises";
import { describe, expect, it } from "vitest";
import { countFile } from "../../../src/core/code/count/index.js";
import type { FileCount } from "../../../src/core/types/code.js";

/*
 * Row 015-131: after `<`, tree-sitter-tsx 0.23.2 reads `unique`, `keyof`,
 * `infer`, `abstract`, `never` and `unknown` as the keywords that start a
 * type, and `readonly` too before `[`, `(` or a template, even where `<` is
 * a comparison. So `size < unique.length` is a parse error, though each of
 * them is a valid identifier. The counter parses each such word that the
 * grammar reads in an error as an identifier of the same length.
 */

const cc = (count: FileCount) => count.functions.map((f) => [f.qualifiedName, f.complexity]);

describe("a contextual type keyword after `<` (row 015-131)", () => {
  it("parses `size < unique.length` as a comparison", async () => {
    const last = "export const after = (a) => a ?? 1;";
    const text = [
      "function grow(unique, size) {",
      "  while (size < unique.length) size *= 2;",
      "  return size;",
      "}",
      last,
    ].join("\n");
    const count = await countFile(text, "typescript");
    expect({ errors: count.errors, cc: cc(count) }).toEqual({
      errors: [],
      cc: [
        ["grow", 2],
        ["after", 2],
      ],
    });
    expect(count.functions[1]?.range).toEqual({
      startLine: 5,
      startColumn: last.indexOf("(a)") + 1,
      endLine: 5,
      endColumn: last.length,
    });
  });

  it("parses every such word, in each place a comparison's right side can be", async () => {
    const words = ["unique", "keyof", "infer", "abstract", "never", "unknown", "readonly"];
    const shapes = ["a < W", "a <W.b", "a < W[0]", "a < W()", "a < W`x`", "a < W ? 1 : 2"];
    for (const word of words) {
      for (const shape of shapes) {
        const expr = shape.replaceAll("W", word);
        const text = `export function f(a, ${word}) {\n  return (${expr}) && a;\n}`;
        const count = await countFile(text, "typescript");
        const decisions = shape.includes("?") ? 3 : 2;
        expect({ expr, errors: count.errors, cc: cc(count) }).toEqual({
          expr,
          errors: [],
          cc: [["f", decisions]],
        });
      }
    }
  });

  it("keeps the counts of code after the comparison", async () => {
    const text = [
      "function scan(keyof, xs) {",
      "  for (let i = 0; i < keyof.length; i++) {",
      "    if (xs[i] && keyof[i] || i < unknown) xs.forEach((x) => x ?? i);",
      "  }",
      "}",
    ].join("\n");
    const count = await countFile(text, "typescript");
    expect({ errors: count.errors, cc: cc(count) }).toEqual({
      errors: [],
      cc: [
        ["scan", 5],
        ["scan.<forEach>", 2],
      ],
    });
  });

  it("leaves the same words in types as they are", async () => {
    const text = [
      "type K<T> = Array<keyof T>;",
      "type E<T> = T extends Array<infer U> ? U : never;",
      "type R = Map<readonly string[], unknown>;",
      "type C = Set<abstract new () => object>;",
      "declare const s: Set<unique symbol>;",
      "export const g = (o) => pick<keyof typeof o>(o) || 1;",
    ].join("\n");
    const count = await countFile(text, "typescript");
    expect({ errors: count.errors, cc: cc(count) }).toEqual({ errors: [], cc: [["g", 2]] });
  });

  it("still lists an error beside the word", async () => {
    const text = "const a = 1;\nconst b = a < unique.length +;\nconst c = 2;";
    const count = await countFile(text, "typescript");
    expect(count.errors.map((e) => e.startLine)).toEqual([2]);
  });

  it("hashes the body's own word, not the one it is parsed as", async () => {
    const hash = async (text: string) =>
      (await countFile(text, "typescript")).functions[0]?.bodyHash;
    const own = await hash("function f(a) { return a < unique.length; }");
    expect(own).not.toBe(await hash("function f(a) { return a < ______.length; }"));
  });

  it("counts the three files of the 0.1.751 trial with no error range", async () => {
    const files = [
      "../../../src/core/state/sink.ts",
      "../../../src/core/store/repos/results.ts",
      "../../../src/core/runner-host/remote/blob-cache.ts",
    ];
    const names: string[] = [];
    for (const file of files) {
      const text = await readFile(new URL(file, import.meta.url));
      const count = await countFile(text.toString(), "typescript");
      expect({ file, errors: count.errors }).toEqual({ file, errors: [] });
      names.push(...count.functions.map((f) => f.qualifiedName));
    }
    expect(names).toEqual(
      expect.arrayContaining([
        "scoped",
        "createResultRepo",
        "createResultRepo.keysWithResults",
        "createBlobCache",
        "createBlobCache.blobs",
        "createBlobCache.blobs.worker",
      ]),
    );
  });
});
