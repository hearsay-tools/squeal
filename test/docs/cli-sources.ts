/**
 * Row 005-167: the real inputs of the command check, read once: every
 * `src/cli` file, the files a dispatcher imports its constants from, the
 * help `main` prints, and `reference/commands.json`. Printing help runs no
 * command: `main` answers `--help` before it calls one.
 */
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { main } from "../../src/cli/main.js";
import { CATALOG_FILE } from "./cli-catalog.js";
import { DISPATCHERS } from "./cli-classes.js";
import { registeredCommands, type SourceFile, valueImports } from "./cli-discovery.js";

export const ROOT = fileURLToPath(new URL("../../", import.meta.url));

function read(path: string): SourceFile {
  return { path, text: readFileSync(join(ROOT, path), "utf8") };
}

/** Every `.ts` file under `src/cli`, and each dispatcher's value imports outside it. */
export function cliFiles(): Map<string, SourceFile> {
  const files = new Map<string, SourceFile>();
  for (const entry of readdirSync(join(ROOT, "src/cli"), { recursive: true, encoding: "utf8" })) {
    if (!entry.endsWith(".ts") || entry.endsWith(".d.ts")) continue;
    const path = `src/cli/${entry.split("\\").join("/")}`;
    files.set(path, read(path));
  }
  for (const dispatcher of Object.keys(DISPATCHERS)) {
    const file = files.get(dispatcher);
    if (file === undefined) continue;
    for (const path of valueImports(file)) if (!files.has(path)) files.set(path, read(path));
  }
  return files;
}

/** What `main` prints for `argv`, and its exit code. */
export function printed(argv: readonly string[]): { code: number; out: string } {
  let out = "";
  const code = main(argv, { stdout: (text) => (out += text), stderr: (text) => (out += text) });
  if (typeof code !== "number") throw new Error(`squeal ${argv.join(" ")} did not answer at once`);
  return { code, out };
}

/** `squeal --help` and each registered command's `--help`. */
export function helpTexts(files: ReadonlyMap<string, SourceFile>): string[] {
  const mainText = files.get("src/cli/main.ts")?.text ?? "";
  const commands = registeredCommands(mainText);
  return [printed(["--help"]).out, ...commands.map((command) => printed([command, "--help"]).out)];
}

export function catalogText(): string {
  return readFileSync(join(ROOT, CATALOG_FILE), "utf8");
}
