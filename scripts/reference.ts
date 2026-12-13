/*
 * Row 005-170 (spec 005 D6): write the catalog into every live skill from `reference/*.json`.
 *
 *   pnpm exec tsx scripts/reference.ts           # write the copies that differ
 *   pnpm exec tsx scripts/reference.ts --check   # exit 1 naming each copy that differs
 *
 * Exit 2 names every problem of the input files, and nothing is written. `reference/README.md`
 * says what the files hold and how the site takes the catalog.
 */
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { CATALOG_COPIES, generate } from "./reference-generate.js";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const check = process.argv.includes("--check");
const { problems, stale } = generate(root, { check });

if (problems.length > 0) {
  for (const problem of problems) console.error(problem);
  console.error("reference: fix the files above; no catalog was written");
  process.exit(2);
}
if (check && stale.length > 0) {
  for (const copy of stale) console.error(`${copy}: differs from reference/*.json`);
  console.error("reference: run `pnpm exec tsx scripts/reference.ts` and commit the copies");
  process.exit(1);
}
console.log(
  check
    ? `reference: all ${CATALOG_COPIES.length} catalog copies are current`
    : `reference: wrote ${stale.length} of ${CATALOG_COPIES.length} catalog copies`,
);
