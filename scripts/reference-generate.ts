/*
 * Row 005-170 (spec 005 D6): the catalog's copies. Each live skill (Claude Code, the Codex
 * runtime, Antigravity, Pi) carries `references/catalog.md`, the render of `reference/*.json`;
 * the site serves the same bytes as `https://squeal.hearsay.tools/reference.md`. Reading,
 * rendering and comparing only: no command the data names is run.
 */
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import {
  parseReferenceFile,
  REFERENCE_FILES,
  REFERENCE_KINDS,
  type Reference,
  ReferenceProblems,
} from "./reference-format.js";
import { renderCatalog } from "./reference-render.js";

const SKILL_DIRS = [
  "plugins/claude-code/skills/squeal",
  "plugins/codex-runtime/skills/squeal",
  "plugins/antigravity/skills/squeal",
  "plugins/pi/skills/squeal",
] as const;

/** The four live skills, each pointing at its catalog. */
export const SKILL_COPIES: readonly string[] = SKILL_DIRS.map((dir) => `${dir}/SKILL.md`);
/** Where the catalog is written, one per live skill, in `SKILL_COPIES`' order. */
export const CATALOG_COPIES: readonly string[] = SKILL_DIRS.map(
  (dir) => `${dir}/references/catalog.md`,
);

/** The catalog rendered from `root`'s reference files, or every problem that stops it. */
export function renderTree(root: string): { catalog: string | null; problems: string[] } {
  const problems: string[] = [];
  const parsed: Partial<Record<keyof Reference, unknown>> = {};
  for (const kind of REFERENCE_KINDS) {
    const path = join(root, REFERENCE_FILES[kind]);
    if (!existsSync(path)) {
      problems.push(`${REFERENCE_FILES[kind]}: missing`);
      continue;
    }
    try {
      parsed[kind] = parseReferenceFile(kind, readFileSync(path, "utf8"));
    } catch (error) {
      if (!(error instanceof ReferenceProblems)) throw error;
      problems.push(...error.problems);
    }
  }
  if (problems.length > 0) return { catalog: null, problems };
  return { catalog: renderCatalog(parsed as Reference), problems };
}

/**
 * The copies under `root` that differ from the rendered catalog, written unless `check`.
 * Nothing is written while any input has a problem.
 */
export function generate(
  root: string,
  { check }: { check: boolean },
): { problems: string[]; stale: string[] } {
  const { catalog, problems } = renderTree(root);
  if (catalog === null) return { problems, stale: [] };
  const stale = CATALOG_COPIES.filter((copy) => {
    const path = join(root, copy);
    return !existsSync(path) || readFileSync(path, "utf8") !== catalog;
  });
  if (!check) {
    for (const copy of stale) {
      mkdirSync(dirname(join(root, copy)), { recursive: true });
      writeFileSync(join(root, copy), catalog);
    }
  }
  return { problems, stale };
}

/** How the published `reference.md` differs from the catalog, byte for byte; empty when equal. */
export function comparePublished(published: Buffer, catalog: string): string[] {
  if (published.length === 0) return ["the published reference.md is empty"];
  if (published.equals(Buffer.from(catalog, "utf8"))) return [];
  const site = published.toString("utf8").split("\n");
  const ours = catalog.split("\n");
  let line = 0;
  while (line < site.length && line < ours.length && site[line] === ours[line]) line++;
  // Equal text from unequal bytes: bytes that are not UTF-8 decode to the same replacement text.
  if (line === site.length && line === ours.length) {
    return ["the published reference.md differs from the catalog in bytes that are not UTF-8"];
  }
  const show = (text: string | undefined) =>
    text === undefined ? "(end of file)" : JSON.stringify(text);
  return [
    `the published reference.md differs from the catalog at line ${line + 1}: published ${show(site[line])}, catalog ${show(ours[line])}`,
  ];
}
