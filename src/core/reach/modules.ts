import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { init, parse } from "es-module-lexer";
import type { AbsolutePath, RelativePath } from "../types/common.js";
import type { ModuleFacts } from "./types.js";

/*
 * Spec 015 D11: whether a module is a barrel, a module of imports and
 * re-exports only, read from its bytes with es-module-lexer, which lexes
 * TypeScript. Its `facade` is a module of import and export statements
 * only; a types-only module is one too, so a barrel also needs a value
 * import or re-export. Read only, and only for the candidate cut nodes.
 */

/** The lexer compiles its WebAssembly once; await before `moduleFacts` answers. */
export const lexerReady: Promise<void> = init();

const LEXED = /\.(?:[mc]?[jt]s|[jt]sx)$/;

function isBarrel(root: AbsolutePath, path: RelativePath): boolean {
  if (!LEXED.test(path)) return false;
  try {
    const [imports, , facade] = parse(readFileSync(join(root, path), "utf8"), path);
    const values = imports.filter(
      (i) => (i.type === "static" || i.type === "reexport-star") && !i.typeOnly,
    );
    return facade && values.length > 0;
  } catch {
    return false;
  }
}

/** The facts of the worktree at `root`, each file read once. */
export function moduleFacts(root: AbsolutePath): ModuleFacts {
  const barrels = new Map<RelativePath, boolean>();
  const present = new Map<RelativePath, boolean>();
  return {
    barrel(path) {
      let known = barrels.get(path);
      if (known === undefined) {
        known = isBarrel(root, path);
        barrels.set(path, known);
      }
      return known;
    },
    hasBytes(path) {
      let known = present.get(path);
      if (known === undefined) {
        known = existsSync(join(root, path));
        present.set(path, known);
      }
      return known;
    },
  };
}
