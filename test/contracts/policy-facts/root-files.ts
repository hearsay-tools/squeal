import { mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";

/*
 * Row 032-15: the files at a worktree root that its policy facts read, so
 * Rust can rebuild the root: `squeal.config.json` (`readPolicy`), and
 * `package.json` and every name starting with `vite` (`vitestDetected` reads
 * the root's names and its manifest). A file is its text; a directory is
 * `null`. A root that does not exist is `null`.
 */

export type RootFiles = Readonly<Record<string, string | null>>;

const READ = (name: string) =>
  name === "squeal.config.json" || name === "package.json" || name.startsWith("vite");

export function rootFiles(root: string): RootFiles | null {
  let names: string[];
  try {
    names = readdirSync(root);
  } catch {
    return null;
  }
  const files: Record<string, string | null> = {};
  for (const name of names.filter(READ).sort()) {
    const at = join(root, name);
    files[name] = statSync(at).isDirectory() ? null : readFileSync(at, "utf8");
  }
  return files;
}

/** Writes `files` at `root`, as the Rust tests do. */
export function writeRootFiles(root: string, files: RootFiles): void {
  for (const [name, text] of Object.entries(files)) {
    if (text === null) mkdirSync(join(root, name));
    else writeFileSync(join(root, name), text);
  }
}
