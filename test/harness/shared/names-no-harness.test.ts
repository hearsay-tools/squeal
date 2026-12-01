import { readdirSync, readFileSync } from "node:fs";
import { join, relative } from "node:path";
import { describe, expect, it } from "vitest";
import { CLAUDE_CODE_TRAITS } from "../../../src/harness/claude-code/traits.js";
import { declareHarnessTraits } from "../../../src/harness/shared/traits.js";

/*
 * Row 011-471 (`docs/specifications/011-core/research/harness-traits.md`):
 * with comments stripped, no source under `src/harness/shared` or `src/core`
 * holds a quoted harness name, except `src/core/ps`, which names installed
 * harness processes for `squeal ps` and is no hook moment. Hook rules read
 * `HarnessTraits` on `HookDeps.harness` instead of switching on a name.
 */

const SRC = join(import.meta.dirname, "../../../src");
const SHARED = join(SRC, "harness/shared");
const CORE = join(SRC, "core");
const CORE_PS = join(CORE, "ps");

const HARNESS_NAMES = ["claude-code", "codex", "antigravity", "opencode", "pi"] as const;
const QUOTED_HARNESS = /["'`](claude-code|codex|antigravity|opencode|pi)["'`]/;

/** Matches string/template literals (kept) and block/line comments (stripped). */
const LITERAL_OR_COMMENT =
  /"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|`(?:\\.|[^`\\])*`|\/\*[\s\S]*?\*\/|\/\/[^\n]*/g;

function stripComments(source: string): string {
  return source.replace(LITERAL_OR_COMMENT, (match) =>
    match.startsWith("/*") || match.startsWith("//") ? "" : match,
  );
}

const sources = (dir: string, skip?: string): string[] =>
  readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const full = join(dir, entry.name);
    if (skip !== undefined && full === skip) return [];
    if (entry.isDirectory()) return sources(full, skip);
    return entry.name.endsWith(".ts") ? [full] : [];
  });

const code = (path: string) => stripComments(readFileSync(path, "utf8"));

describe("what names a harness (row 011-471)", () => {
  it("is never a source file under src/harness/shared or src/core (except src/core/ps)", () => {
    for (const path of [...sources(SHARED), ...sources(CORE, CORE_PS)]) {
      const name = relative(SRC, path);
      expect(code(path), name).not.toMatch(QUOTED_HARNESS);
    }
  });

  it("is each waiting-stop adapter's traits.ts and every quoted harness name, so the rule above can fail", () => {
    for (const harness of ["claude-code", "codex", "antigravity"] as const) {
      expect(code(join(SRC, "harness", harness, "traits.ts")), harness).toMatch(QUOTED_HARNESS);
    }
    for (const harness of HARNESS_NAMES) {
      expect(stripComments(`const h = "${harness}";`), harness).toMatch(QUOTED_HARNESS);
      expect(stripComments(`const h = '${harness}';`), harness).toMatch(QUOTED_HARNESS);
      expect(stripComments(`// "${harness}"\n/* '${harness}' */\n`), harness).not.toMatch(
        QUOTED_HARNESS,
      );
    }
  });
});

describe("declareHarnessTraits", () => {
  it("freezes the traits and waitingStop, and rejects a tool in both editTools and readOnlyTools", () => {
    expect(Object.isFrozen(CLAUDE_CODE_TRAITS)).toBe(true);
    expect(Object.isFrozen(CLAUDE_CODE_TRAITS.waitingStop)).toBe(true);
    expect(() =>
      declareHarnessTraits({
        waitingStop: null,
        registrationPrimer: false,
        skill: false,
        editTools: new Set(["edit"]),
        readOnlyTools: new Set(["read", "edit"]),
        shellTool: "bash",
        beforeTool: "every-call",
      }),
    ).toThrow(/edit/);
  });
});
