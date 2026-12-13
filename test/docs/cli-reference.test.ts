/**
 * Row 005-167 (spec 005 D6 as amended 2026-12-13): `reference/commands.json`
 * lists every public command path and flag the CLI registers, and nothing
 * else. Offline, and no command runs: the paths and flags are read from
 * `src/cli`'s source and from the help `main` prints. Each failure names
 * the file to edit. The discovery cases fail when the reading itself stops
 * seeing what the CLI registers, so the comparison cannot pass empty.
 */
import { describe, expect, it } from "vitest";
import { parseCatalog } from "./cli-catalog.js";
import { CLASSES_NOW, compare, discover } from "./cli-compare.js";
import { closure, registeredCommands } from "./cli-discovery.js";
import { catalogText, cliFiles, helpTexts, printed } from "./cli-sources.js";

const files = cliFiles();
const helps = helpTexts(files);
const found = discover(files, helps);
const mainText = files.get("src/cli/main.ts")?.text ?? "";

describe("reference/commands.json", () => {
  it("is a valid catalog", () => {
    const parsed = parseCatalog(catalogText());
    expect("errors" in parsed ? parsed.errors : []).toEqual([]);
  });

  it("lists every public command path and flag, and nothing else", () => {
    const parsed = parseCatalog(catalogText());
    if ("errors" in parsed) throw new Error(parsed.errors.join("\n"));
    expect(compare(parsed.catalog, found)).toEqual([]);
  });
});

describe("the catalog's examples", () => {
  it("each run their own command; a help example prints help and runs nothing", () => {
    const parsed = parseCatalog(catalogText());
    if ("errors" in parsed) throw new Error(parsed.errors.join("\n"));
    for (const { name, example } of parsed.catalog) {
      const argv = example.slice("squeal ".length).split(" ");
      expect(argv.slice(0, name.split(" ").length).join(" "), example).toBe(name);
      // `main` answers `--help` before the command's parser runs.
      if (argv.includes("--help")) expect(printed(argv).code, example).toBe(0);
    }
  });
});

describe("the discovery the comparison reads", () => {
  const registered = registeredCommands(mainText);

  it("reads every COMMANDS entry, each of which main dispatches", () => {
    expect(registered.length).toBeGreaterThanOrEqual(30);
    for (const command of registered) expect(printed([command, "--help"]).code, command).toBe(0);
    expect(printed(["no-such-command", "--help"]).code).toBe(2);
  });

  it("finds each command's module and follows its imports", () => {
    expect([...found.closures.keys()].sort()).toEqual([...registered].sort());
    for (const [command, reach] of found.closures) {
      expect(reach.size, command).toBeGreaterThanOrEqual(2);
    }
    expect(closure("src/cli/ci.ts", files).has("src/cli/ci-select-args.ts")).toBe(true);
  });

  it("reads each dispatcher's subcommands", () => {
    const paths = [...found.paths.keys()];
    expect(paths).toEqual(
      expect.arrayContaining(["ci record", "ci select", "pools list", "--help"]),
    );
    expect(paths).not.toContain("ci");
    expect(paths).not.toContain("pools");
  });

  it("parses the help of every registered public path", () => {
    expect(found.help.size).toBeGreaterThanOrEqual(30);
    expect(found.help.get("ci record")?.forwards).toBe(true);
    expect([...(found.help.get("setup")?.flags ?? [])]).toEqual(
      expect.arrayContaining(["--plan", "--allow-container", "--no-warmup"]),
    );
  });

  it("sees, as a string literal in the command's code, every flag the help prints", () => {
    const unseen: string[] = [];
    for (const [path, { flags }] of found.help) {
      const head = path.split(" ")[0] ?? "";
      const command = CLASSES_NOW.aliases[head] ?? head;
      const reach = found.closures.get(command);
      if (reach === undefined) continue;
      const literals = new Set([...reach].flatMap((file) => found.literals.get(file) ?? []));
      for (const flag of flags) if (!literals.has(flag)) unseen.push(`${path} ${flag}`);
    }
    expect(unseen).toEqual([]);
  });
});
