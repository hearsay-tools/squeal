/**
 * Row 005-167: each kind of drift the command check must catch, made by
 * changing one input of the real check in memory: the CLI's source, its
 * help, the catalog or the classification. No file is written and no
 * command runs.
 */
import { describe, expect, it } from "vitest";
import { type CatalogCommand, parseCatalog } from "./cli-catalog.js";
import { CLASSES_NOW, type Classes, compare, discover } from "./cli-compare.js";
import { registeredCommands, type SourceFile, subcommandWords } from "./cli-discovery.js";
import { catalogText, cliFiles, helpTexts } from "./cli-sources.js";

const FILES = cliFiles();
const HELPS = helpTexts(FILES);
const parsed = parseCatalog(catalogText());
if ("errors" in parsed) throw new Error(parsed.errors.join("\n"));
const CATALOG = parsed.catalog;

function edited(path: string, edit: (text: string) => string): Map<string, SourceFile> {
  const files = new Map(FILES);
  const file = files.get(path);
  if (file === undefined) throw new Error(`${path} is not a CLI file`);
  const text = edit(file.text);
  if (text === file.text) throw new Error(`the edit of ${path} changed nothing`);
  files.set(path, { path, text });
  return files;
}

function withEntry(name: string, edit: (entry: CatalogCommand) => CatalogCommand | null) {
  if (!CATALOG.some((entry) => entry.name === name)) throw new Error(`no entry ${name}`);
  return CATALOG.flatMap((entry) => {
    if (entry.name !== name) return [entry];
    const next = edit(entry);
    return next === null ? [] : [next];
  });
}

function problems(
  catalog: readonly CatalogCommand[] = CATALOG,
  files: ReadonlyMap<string, SourceFile> = FILES,
  helps: readonly string[] = HELPS,
  classes: Classes = CLASSES_NOW,
): string[] {
  return compare(catalog, discover(files, helps, classes), classes);
}

const helpWithout = (text: string) => HELPS.map((help) => help.split(text).join(""));

describe("the command check catches", () => {
  it("nothing in the real inputs", () => {
    expect(problems()).toEqual([]);
  });

  it("a missing command", () => {
    expect(problems(withEntry("ps", () => null))).toContainEqual(
      expect.stringMatching(
        /^reference\/commands\.json: missing command "ps" \(registered in src\/cli\/main\.ts\)/,
      ),
    );
  });

  it("a stale command and an internal one listed", () => {
    const fake = { name: "frobnicate", description: "x", example: "squeal frobnicate", flags: [] };
    const daemon = { ...fake, name: "daemon", example: "squeal daemon" };
    const found = problems([...CATALOG, fake, daemon]);
    expect(found).toContainEqual(expect.stringMatching(/stale command "frobnicate"/));
    expect(found).toContainEqual(expect.stringMatching(/"daemon" is an internal command/));
  });

  it("a new top-level command, with or without help", () => {
    const files = edited("src/cli/main.ts", (t) =>
      t.replace("  ps: psCommand,", "  ps: psCommand,\n  audit: psCommand,"),
    );
    const found = problems(CATALOG, files);
    expect(found).toContainEqual(expect.stringMatching(/missing command "audit"/));
    expect(found).toContainEqual(
      expect.stringMatching(/"squeal audit" is registered but its help prints no usage line/),
    );
  });

  it("a new and a removed subcommand", () => {
    const files = edited("src/cli/ci.ts", (t) =>
      t.replace(
        '  if (sub === "publish") return ciPublishCommand(rest, io);\n',
        '  if (sub === "audit") return 0;\n',
      ),
    );
    const found = problems(CATALOG, files);
    expect(found).toContainEqual(
      expect.stringMatching(/missing command "ci audit" \(registered in src\/cli\/ci\.ts\)/),
    );
    expect(found).toContainEqual(expect.stringMatching(/stale command "ci publish"/));
    expect(found).toContainEqual(
      expect.stringMatching(/the help prints "squeal ci publish", which is not registered/),
    );
  });

  it("a flag the help prints that the catalog lacks", () => {
    const catalog = withEntry("ps", (e) => ({
      ...e,
      flags: e.flags.filter((f) => f.name !== "--locks"),
    }));
    expect(problems(catalog)).toContainEqual(
      expect.stringMatching(/"ps" lacks flag "--locks", which its help prints/),
    );
  });

  it("a parser flag added without help or catalog entry", () => {
    const files = edited("src/cli/ps.ts", (t) => `${t}\nconst SNEAKY = "--sneaky";\n`);
    const found = problems(CATALOG, files);
    expect(found).toContainEqual(expect.stringMatching(/^src\/cli\/ps\.ts reads "--sneaky"/));
    expect(found).toContainEqual(
      expect.stringMatching(/"ps" lacks flag "--sneaky", which src\/cli\/ps\.ts parses/),
    );
  });

  it("a shared parser's flag missing for one of its commands (init --exclude, row 005-71)", () => {
    const catalog = withEntry("init", (e) => ({
      ...e,
      flags: e.flags.filter((f) => f.name !== "--exclude"),
    }));
    expect(problems(catalog)).toEqual([
      'reference/commands.json: "init" lacks flag "--exclude", which src/cli/setup/apply.ts parses for it; add it, or classify it in test/docs/cli-classes.ts NOT_OWN',
    ]);
    const files = edited("src/cli/setup/apply.ts", (t) =>
      t.replace('"--exclude"].find', '"--exclude", "--frob"].find'),
    );
    const found = problems(CATALOG, files);
    expect(found).toContainEqual(expect.stringMatching(/"init" lacks flag "--frob"/));
    expect(found).toContainEqual(expect.stringMatching(/"setup" lacks flag "--frob"/));
  });

  it("a listed flag that neither the help nor the parser has", () => {
    const catalog = withEntry("ps", (e) => ({
      ...e,
      flags: [...e.flags, { name: "--frob", description: "x" }],
    }));
    expect(problems(catalog)).toEqual([
      'reference/commands.json: stale flag "--frob" of "ps": neither its help nor its parser has it',
    ]);
    const files = edited("src/cli/ps.ts", (t) => t.split('"--locks"').join('"--lockz"'));
    const found = problems(CATALOG, files, helpWithout(" [--locks]"));
    expect(found).toContainEqual(expect.stringMatching(/stale flag "--locks" of "ps"/));
  });

  it("a new subcommand dispatch outside the classification", () => {
    const files = edited(
      "src/cli/export.ts",
      (t) => `${t}\nfunction f(args: string[]) {\n  const [verb, ...rest] = args;\n}\n`,
    );
    expect(problems(CATALOG, files)).toContainEqual(
      expect.stringMatching(
        /^src\/cli\/export\.ts dispatches on "verb": name it in test\/docs\/cli-classes\.ts/,
      ),
    );
  });

  it("a stale classification", () => {
    const files = edited("src/cli/remove.ts", (t) => t.split('"--porcelain"').join('"--short"'));
    const found = problems(CATALOG, files);
    expect(found).toContainEqual(
      expect.stringMatching(/stale foreign flag "--porcelain" of src\/cli\/remove\.ts/),
    );
    expect(found).toContainEqual(expect.stringMatching(/^src\/cli\/remove\.ts reads "--short"/));
    const classes = {
      ...CLASSES_NOW,
      internal: { ...CLASSES_NOW.internal, "ci gone": { startedBy: "x", flags: [] } },
      aliases: { ...CLASSES_NOW.aliases, rm: "remove" },
      notOwn: { ps: { "src/cli/ps.ts": { flags: ["--gone"], why: "x" } } },
    };
    expect(problems(CATALOG, FILES, HELPS, classes)).toEqual([
      'test/docs/cli-classes.ts: stale internal command "ci gone": not registered',
      'test/docs/cli-classes.ts: stale alias "rm": not registered',
      'test/docs/cli-classes.ts: stale NOT_OWN "--gone" of src/cli/ps.ts for "ps"',
    ]);
  });

  it("a forwarding command whose description does not say so", () => {
    const catalog = withEntry("hold", (e) => ({ ...e, description: "Runs a command on hold." }));
    expect(problems(catalog)).toEqual([
      'reference/commands.json: "hold" forwards the command after `--`; its description must say so',
    ]);
  });
});

describe("discovery fails closed", () => {
  const main = FILES.get("src/cli/main.ts")?.text ?? "";

  it("on a COMMANDS entry it cannot read, or no COMMANDS at all", () => {
    expect(() =>
      registeredCommands(main.replace("  ps: psCommand,", "  ...more,\n  ps: psCommand,")),
    ).toThrow(/unreadable entry/);
    expect(() => registeredCommands(main.replace("const COMMANDS", "const ALL_COMMANDS"))).toThrow(
      /no `const COMMANDS/,
    );
  });

  it("on a subcommand constant it cannot resolve", () => {
    expect(() => subcommandWords("if (sub === UNKNOWN_CHILD) {}", "sub", new Map())).toThrow(
      /UNKNOWN_CHILD/,
    );
  });

  it("without main.ts or a classified dispatcher", () => {
    const files = new Map(FILES);
    files.delete("src/cli/remote.ts");
    expect(() => discover(files, HELPS)).toThrow(/dispatcher src\/cli\/remote\.ts does not exist/);
    files.delete("src/cli/main.ts");
    expect(() => discover(files, HELPS)).toThrow(/main\.ts is not among the files read/);
  });
});
