import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { COMMAND_LINE_PATH_BYTES, commandLineBytes } from "../../../src/core/fs/command-line.js";
import { PATH_BOUNDS_CASES } from "./cases.js";
import { generatePathBounds, PATH_BOUNDS_FILE, pathBoundsText } from "./generate.js";

/*
 * Spec 032 D13 (row 018-111): `path-bounds.jsonl` is what TypeScript puts
 * on one command line now. A change that moves any output fails here until
 * the file is rewritten (`pnpm exec tsx
 * test/contracts/path-bounds/generate.ts --write`) and a rust-parity row
 * says so. POSIX only: pytest's arguments are paths from its cwd by the
 * platform's separator.
 */

const bytes = (paths: readonly string[], prefix = "") =>
  paths.reduce((sum, path) => sum + commandLineBytes(`${prefix}${path}`), 0);

describe.skipIf(process.platform === "win32")("golden path-bounds cases (spec 032 D13)", () => {
  it("path-bounds.jsonl is what the TypeScript code gives now", () => {
    const generated = generatePathBounds();
    const stored = readFileSync(PATH_BOUNDS_FILE, "utf8");
    if (stored !== pathBoundsText(generated)) {
      const lines = stored.split("\n");
      const differing = generated
        .map((line, i) => (line === lines[i] ? null : i === 0 ? "the header" : `line ${i + 1}`))
        .filter((d) => d !== null);
      expect.fail(
        `path-bounds.jsonl differs from the TypeScript code; differing: ${differing.slice(0, 10).join(", ")}. ` +
          "Rewrite it with `pnpm exec tsx test/contracts/path-bounds/generate.ts --write` only for " +
          "a deliberate change, and add a rust-parity row.",
      );
    }
  });

  it("covers every kind the README lists, each on both sides of the bound", () => {
    const names = (kind: string) =>
      PATH_BOUNDS_CASES.filter((c) => c.kind === kind).map((c) => c.name);
    expect(names("listing-pathspecs")).toEqual(
      expect.arrayContaining(["16 KiB exactly", "16 KiB and 1 byte", "101 directories"]),
    );
    expect(names("pytest-argv")).toEqual(
      expect.arrayContaining(["16 KiB exactly", "16 KiB and 1 byte"]),
    );
    expect(names("tree-paths")).toEqual(
      expect.arrayContaining(["16 KiB exactly", "16 KiB and 1 byte", "257 paths"]),
    );
  });

  it("answers tree membership alike on both sides of both caps, never the ignored path (review 0.1.806 B1)", () => {
    const members = PATH_BOUNDS_CASES.filter((c) => c.kind === "tree-members").map((c) => ({
      name: c.name,
      ...(c.output as { wholeTree: boolean; members: string[] }),
    }));
    expect(members.map((m) => [m.name, m.wholeTree])).toEqual([
      ["few", false],
      ["16 KiB exactly", false],
      ["16 KiB and 1 byte", true],
      ["257 paths", true],
    ]);
    for (const m of members) {
      expect({ name: m.name, members: m.members }).toEqual({
        name: m.name,
        members: ["src/zażółć.ts", "new-ż.ts", "日本/テスト.ts"],
      });
    }
  });

  it("puts the bound cases exactly at it and one byte past it", () => {
    const at = (kind: string, name: string) => {
      const found = PATH_BOUNDS_CASES.find((c) => c.kind === kind && c.name === name);
      if (found === undefined) throw new Error(`no ${kind} ${name}`);
      return found;
    };
    for (const [name, total] of [
      ["16 KiB exactly", COMMAND_LINE_PATH_BYTES],
      ["16 KiB and 1 byte", COMMAND_LINE_PATH_BYTES + 1],
    ] as const) {
      const listing = at("listing-pathspecs", name).output as { directories: string[] };
      expect(bytes(listing.directories)).toBe(total);
      const pytest = at("pytest-argv", name).input as { files: string[] };
      expect(bytes(pytest.files)).toBe(total);
      const tree = at("tree-paths", name).input as { paths: string[] };
      expect(bytes(tree.paths, ":(literal)")).toBe(total);
      const members = at("tree-members", name).input as { paths: string[] };
      expect(bytes(members.paths, ":(literal)")).toBe(total);
    }
    const one = (kind: string, name: string) =>
      (at(kind, name).output as { batches: unknown[] }).batches.length;
    expect([one("pytest-argv", "16 KiB exactly"), one("pytest-argv", "16 KiB and 1 byte")]).toEqual(
      [1, 2],
    );
    expect(
      (at("tree-paths", "16 KiB and 1 byte").output as { pathspecs: unknown }).pathspecs,
    ).toBeNull();
    expect(
      (at("listing-pathspecs", "16 KiB and 1 byte").output as { pathspecs: unknown[] }).pathspecs,
    ).toEqual([]);
  });
});
