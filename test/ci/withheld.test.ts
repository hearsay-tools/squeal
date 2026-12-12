import { describe, expect, it } from "vitest";
import { shownName, withheldLine, withheldOf } from "../../src/core/ci/withheld.js";

/*
 * Row 018-110 (spec 018 D8): the cause and test files of a whole-run
 * withhold, read from the evidence lines `evidence.cjs` writes, and the
 * line `ci record` prints. The real hooks' lines are in
 * `test/cli/ci-record-withheld.test.ts` and `test/ci/record-workers.test.ts`.
 */

/** An evidence line as `evidence.cjs` writes it. */
type Line = { w?: unknown[]; t?: unknown[]; c?: unknown; f?: unknown };
const all = (c: unknown, f: unknown): Line => ({ w: [], t: [""], c, f });
const lines = (...each: Line[]): Line[] => each;

describe("withheldOf", () => {
  it("is undefined when no line withholds every path", () => {
    expect(withheldOf(lines({ w: ["a.txt"], t: ["out"] }, { t: [] }, {}))).toBeUndefined();
  });

  it("gathers each cause and test file, sorted, and whether a process knew none", () => {
    const read = lines(
      all("foreign", "t/b.test.ts"),
      all("unhooked", "t/a.test.ts"),
      all("foreign", "t/b.test.ts"),
    );
    expect(withheldOf(read)).toEqual({
      causes: ["foreign", "unhooked"],
      files: ["t/a.test.ts", "t/b.test.ts"],
      unknownFile: false,
    });
    expect(withheldOf([all("foreign", null)])).toEqual({
      causes: ["foreign"],
      files: [],
      unknownFile: true,
    });
  });

  it("reads a line without a cause, or with one it does not know, as unknown", () => {
    expect(withheldOf(lines({ w: [], t: [""] }, all("other", "a.test.ts")))).toEqual({
      causes: ["unknown"],
      files: ["a.test.ts"],
      unknownFile: true,
    });
  });
});

describe("withheldLine", () => {
  const tail =
    "which this recording cannot follow, so ci export can use no test file of this command";
  it("names up to three files, and the count of the rest", () => {
    const files = ["a.test.ts", "b.test.ts", "c.test.ts", "d.test.ts", "e.test.ts"];
    expect(withheldLine({ causes: ["foreign"], files, unknownFile: false })).toBe(
      `a.test.ts, b.test.ts, c.test.ts and 2 more started a process under another squeal ci record, ${tail}; run those tests outside the recorded command`,
    );
  });

  it("names a process tied to no known test file beside the known ones, and says to move it", () => {
    const line = withheldLine({ causes: ["foreign"], files: ["a.test.ts"], unknownFile: true });
    expect(line).toBe(
      `a.test.ts and a process tied to no known test file started a process under another squeal ci record, ${tail}; run a.test.ts outside the recorded command, and move the other process or setup step out of it`,
    );
  });

  it("assumes no test when no file is known (review 0.1.805 S2)", () => {
    const line = withheldLine({ causes: ["unknown"], files: [], unknownFile: true });
    expect(line).toBe(
      "a process tied to no known test file (such as a setup step) started a process this recording cannot follow, so ci export can use no test file of this command; move that process or setup step out of the recorded command",
    );
  });

  it("shows each name through shownName, the raw names kept", () => {
    const withheld = { causes: ["foreign" as const], files: ["a\nb.test.ts"], unknownFile: false };
    const line = withheldLine(withheld);
    expect(line).not.toContain("\n");
    expect(line).toContain('"a\\nb.test.ts" started');
    expect(withheld.files).toEqual(["a\nb.test.ts"]);
  });

  it("says only that it started a process it cannot follow when the causes differ", () => {
    const line = withheldLine({
      causes: ["foreign", "unhooked"],
      files: ["a.test.ts"],
      unknownFile: false,
    });
    expect(line).toBe(
      "a.test.ts started a process this recording cannot follow, so ci export can use no test file of this command; run a.test.ts outside the recorded command",
    );
  });
});

describe("shownName (review 0.1.805 S3)", () => {
  it("keeps an ordinary name, spaces and non-ASCII letters too", () => {
    for (const name of ["a.test.ts", "dir/ünï cöde.test.ts", 'q"uote\\back.test.ts']) {
      expect(shownName(name)).toBe(name);
    }
  });

  it("quotes a name with a control character and escapes each", () => {
    expect(shownName("a\nb.test.ts")).toBe('"a\\nb.test.ts"');
    expect(shownName("a\rb.test.ts")).toBe('"a\\rb.test.ts"');
    expect(shownName("a\u001b[31mb.test.ts")).toBe('"a\\u001b[31mb.test.ts"');
    expect(shownName("a\u009bb\u007fc\u2028d.ts")).toBe('"a\\u009bb\\u007fc\\u2028d.ts"');
    expect(shownName('a\t"b.ts')).toBe('"a\\t\\"b.ts"');
  });

  it("gives one line, whatever the name holds", () => {
    for (let code = 0; code < 0xa0; code += 1) {
      const shown = shownName(`a${String.fromCharCode(code)}b`);
      const breaks = [...shown].filter((c) =>
        [0x0a, 0x0d, 0x1b, 0x9b].includes(c.codePointAt(0) ?? 0),
      );
      expect(breaks, String(code)).toEqual([]);
    }
  });
});
