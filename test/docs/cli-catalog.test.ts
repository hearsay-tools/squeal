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

describe("command entries use the renderer's strict reader", () => {
  it("accepts a subcommand, flags and inline code", () => {
    expect(parseCatalog(JSON.stringify([good]))).toEqual([good]);
  });

  it.each([
    ["a name with the squeal prefix", { name: "squeal status" }],
    ["a malformed path", { name: "ci  proof" }],
    ["a repeated flag", { flags: [flag, flag] }],
    ["a flag with its value", { flags: [{ ...flag, name: "--out <dir>" }] }],
    ["a flag that is not an object", { flags: ["--json"] }],
    ["a missing flag description", { flags: [{ name: "--json" }] }],
    ["a bare URL", { description: "see https://example.com" }],
  ])("rejects %s and names the source", (_, edit) => {
    expect(() => parseCatalog(JSON.stringify([{ ...good, ...edit }]))).toThrow(
      "reference/commands.json",
    );
  });
});
