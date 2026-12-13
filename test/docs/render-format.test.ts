/**
 * Row 005-170 (spec 005 D6, `tasks/wave-48.md` "Shared format"): the four `reference/*.json`
 * files are read strictly. Each problem names the file to edit, the entry and the field, and
 * every problem of a file is reported at once. Nothing here runs a command the data names.
 */
import { describe, expect, it } from "vitest";
import {
  parseReferenceFile,
  REFERENCE_FILES,
  ReferenceProblems,
} from "../../scripts/reference-format.js";

const command = {
  name: "status",
  description: "Prints the current results; `--wait` waits for them.",
  example: "squeal status --wait 60000",
  flags: [{ name: "--json", description: "Prints the status as JSON." }],
};
const setting = { name: "ci.proof.ignore", description: "Paths CI proof ignores.", default: "[]" };

function problems(kind: keyof typeof REFERENCE_FILES, value: unknown): readonly string[] {
  try {
    parseReferenceFile(kind, typeof value === "string" ? value : JSON.stringify(value));
  } catch (error) {
    if (error instanceof ReferenceProblems) return error.problems;
    throw error;
  }
  return [];
}

describe("a reference file", () => {
  it("parses a well-formed commands file and settings file, keeping source order", () => {
    const second = { ...command, name: "ci proof", example: "squeal ci proof", flags: [] };
    expect(parseReferenceFile("commands", JSON.stringify([command, second]))).toEqual([
      command,
      second,
    ]);
    expect(parseReferenceFile("pools", JSON.stringify([setting]))).toEqual([setting]);
  });

  it("names the file to edit in every problem", () => {
    for (const kind of ["commands", "repository", "host", "pools"] as const) {
      const found = problems(kind, []);
      expect(found).toEqual([`${REFERENCE_FILES[kind]}: holds no entries`]);
    }
  });

  it("refuses text that is not JSON, and JSON that is not an array", () => {
    expect(problems("commands", "")[0]).toMatch(/^reference\/commands\.json: not JSON: /);
    expect(problems("host", "[{]")[0]).toMatch(/^reference\/host\.json: not JSON: /);
    expect(problems("host", { "capacity.hostSlots": setting })).toEqual([
      "reference/host.json: must be a JSON array of entries, not a map",
    ]);
    expect(problems("pools", [null, "x"])).toEqual([
      "reference/pools.json: entry 1: must be an object",
      "reference/pools.json: entry 2: must be an object",
    ]);
  });

  it("refuses missing, extra and mistyped fields", () => {
    const { default: _, ...noDefault } = setting;
    expect(problems("repository", [noDefault])).toEqual([
      'reference/repository.json: entry 1 ("ci.proof.ignore"): default: missing',
    ]);
    expect(problems("repository", [{ ...setting, scope: "repo" }])).toEqual([
      'reference/repository.json: entry 1 ("ci.proof.ignore"): scope: not a field of a setting',
    ]);
    expect(problems("repository", [{ ...setting, default: [] }])).toEqual([
      'reference/repository.json: entry 1 ("ci.proof.ignore"): default: must be a string',
    ]);
    expect(problems("commands", [{ ...command, flags: "--json" }])).toEqual([
      'reference/commands.json: entry 1 ("status"): flags: must be an array',
    ]);
    expect(problems("commands", [{ ...command, flags: [{ name: "--json" }] }])).toEqual([
      'reference/commands.json: entry 1 ("status"): flags[1] ("--json"): description: missing',
    ]);
  });

  it("refuses duplicate names in a file and duplicate flags in a command", () => {
    expect(problems("host", [setting, { ...setting }])).toEqual([
      'reference/host.json: entry 2 ("ci.proof.ignore"): name: duplicates entry 1',
    ]);
    const flag = command.flags[0];
    expect(problems("commands", [{ ...command, flags: [flag, flag] }])).toEqual([
      'reference/commands.json: entry 1 ("status"): flags[2] ("--json"): name: duplicates flags[1]',
    ]);
  });

  it("checks command and flag spellings and refuses inherited field names", () => {
    expect(problems("commands", [{ ...command, name: "bad.command" }]).join()).toContain(
      "command path",
    );
    const flags = [{ name: "json", description: "Print JSON." }];
    expect(problems("commands", [{ ...command, flags }]).join()).toContain("flag name");
    expect(problems("host", [{ ...setting, constructor: true }]).join()).toContain("not a field");
  });

  it("keeps every field to one trimmed, non-empty line", () => {
    expect(problems("pools", [{ ...setting, description: "One.\nTwo." }])).toEqual([
      'reference/pools.json: entry 1 ("ci.proof.ignore"): description: must be one line',
    ]);
    expect(problems("pools", [{ ...setting, default: "" }])).toEqual([
      'reference/pools.json: entry 1 ("ci.proof.ignore"): default: must not be empty',
    ]);
    expect(problems("pools", [{ ...setting, name: " ci" }])).toEqual([
      'reference/pools.json: entry 1 (" ci"): name: has leading or trailing spaces',
    ]);
  });

  it("keeps names, defaults, examples and flags plain, and examples starting `squeal `", () => {
    expect(problems("commands", [{ ...command, name: "squeal status" }])).toEqual([
      'reference/commands.json: entry 1 ("squeal status"): name: drop the `squeal ` prefix',
    ]);
    expect(problems("commands", [{ ...command, example: "status --json" }])).toEqual([
      'reference/commands.json: entry 1 ("status"): example: must start with `squeal `',
    ]);
    expect(problems("commands", [{ ...command, example: "`squeal status`" }])).toEqual([
      'reference/commands.json: entry 1 ("status"): example: must be plain text, without backticks',
    ]);
    expect(problems("repository", [{ ...setting, default: "`[]`" }])).toEqual([
      'reference/repository.json: entry 1 ("ci.proof.ignore"): default: must be plain text, without backticks',
    ]);
    expect(problems("repository", [{ ...setting, name: "ci proof" }])).toEqual([
      'reference/repository.json: entry 1 ("ci proof"): name: a setting path has no spaces',
    ]);
  });

  it("allows inline code in a description, but no links, HTML, headings or tables", () => {
    const say = (description: string) => problems("host", [{ ...setting, description }]);
    expect(say("Uses `a | b` and `<path>` in code.")).toEqual([]);
    const where = 'reference/host.json: entry 1 ("ci.proof.ignore"): description:';
    expect(say("See [the guide](https://x).")).toEqual([`${where} no Markdown links`]);
    expect(say("See https://x")).toEqual([`${where} no Markdown links`]);
    expect(say("Uses <b>bold</b>.")).toEqual([`${where} no HTML`]);
    expect(say("# Heading")).toEqual([`${where} no headings`]);
    expect(say("a | b")).toEqual([`${where} no tables: put \`|\` in inline code`]);
    expect(say("Opens `code but never closes.")).toEqual([`${where} unclosed inline code`]);
  });
});
