/**
 * Row 005-167: the strict reader of `reference/commands.json` refuses each
 * malformed shape with one named problem, and takes inline code that holds
 * `<dir>` or `a|b`.
 */
import { describe, expect, it } from "vitest";
import { parseCatalog } from "./cli-catalog.js";

const flag = { name: "--json", description: "Prints `--out <dir>` as JSON; `load|environment`." };
const good = {
  name: "ci proof",
  description: "Proves a tree.",
  example: "squeal ci proof --against main",
  flags: [flag],
};

function errorsOf(value: unknown): readonly string[] {
  const result = parseCatalog(typeof value === "string" ? value : JSON.stringify(value));
  return "errors" in result ? result.errors : [];
}

describe("parseCatalog", () => {
  it("takes a well-formed catalog", () => {
    expect(
      errorsOf([good, { ...good, name: "--help", example: "squeal --help", flags: [] }]),
    ).toEqual([]);
  });

  it.each([
    ["text that is not JSON", "[", /not valid JSON/],
    ["an object", { commands: [good] }, /must be a non-empty JSON array/],
    ["an empty array", [], /must be a non-empty JSON array/],
    ["a repeated command", [good, good], /repeats command "ci proof"/],
    [
      "a name with the squeal prefix",
      [{ ...good, name: "squeal status" }],
      /"name" must be a command path/,
    ],
    ["a name in backticks", [{ ...good, name: "`status`" }], /"name" must be a command path/],
    ["an unknown key", [{ ...good, hidden: true }], /unknown key "hidden"/],
    [
      "a missing key",
      [{ name: "ps", description: "x", example: "squeal ps" }],
      /missing key "flags"/,
    ],
    [
      "a description on two lines",
      [{ ...good, description: "a\nb" }],
      /"description" is not one line/,
    ],
    ["an empty description", [{ ...good, description: "" }], /"description" is empty/],
    ["a table", [{ ...good, description: "a | b" }], /holds a table/],
    ["a link", [{ ...good, description: "see [docs](x)" }], /holds a link/],
    ["a bare URL", [{ ...good, description: "see https://example.com" }], /holds a link/],
    ["HTML", [{ ...good, description: "a <b>bold</b> claim" }], /holds HTML/],
    ["a heading", [{ ...good, description: "## Usage" }], /starts like a heading/],
    ["an unclosed backtick", [{ ...good, description: "a `b" }], /unclosed backtick/],
    [
      "an example without the CLI name",
      [{ ...good, example: "ci proof" }],
      /"example" must start with "squeal "/,
    ],
    [
      "an example in backticks",
      [{ ...good, example: "`squeal ps`" }],
      /"example" must be plain text/,
    ],
    ["a repeated flag", [{ ...good, flags: [flag, flag] }], /repeats flag "--json"/],
    [
      "a flag without dashes",
      [{ ...good, flags: [{ ...flag, name: "json" }] }],
      /"name" must be a flag/,
    ],
    [
      "a flag with its value",
      [{ ...good, flags: [{ ...flag, name: "--out <dir>" }] }],
      /"name" must be a flag/,
    ],
    ["a flag that is not an object", [{ ...good, flags: ["--json"] }], /must be an object/],
    ["flags that are not an array", [{ ...good, flags: {} }], /"flags" must be an array/],
  ])("refuses %s", (_name, value, error) => {
    const errors = errorsOf(value);
    expect(errors).toHaveLength(1);
    expect(errors[0]).toMatch(error);
  });
});
