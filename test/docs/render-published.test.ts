/**
 * Row 005-170 (spec 005 D6): the site's `https://squeal.hearsay.tools/reference.md` is the
 * released tree's catalog, byte for byte. The comparison runs only when
 * `SQUEAL_PUBLISHED_REFERENCE` names a local copy (`.github/workflows/docs-drift.yml` fetches
 * it); this suite never reads the network:
 *
 *   SQUEAL_PUBLISHED_REFERENCE=/path/to/reference.md \
 *     pnpm exec vitest run test/docs/render-published.test.ts
 */
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { comparePublished, renderTree } from "../../scripts/reference-generate.js";

const ROOT = join(import.meta.dirname, "../..");
const published = process.env.SQUEAL_PUBLISHED_REFERENCE;

describe("the published catalog", () => {
  it("matches when the bytes are equal, and names the first differing line when not", () => {
    const catalog = "# Squeal reference\n\nOne.\n\nTwo.\n";
    expect(comparePublished(Buffer.from(catalog), catalog)).toEqual([]);
    expect(comparePublished(Buffer.from(catalog.replace("Two", "Three")), catalog)).toEqual([
      'the published reference.md differs from the catalog at line 5: published "Three.", catalog "Two."',
    ]);
    expect(comparePublished(Buffer.from(`${catalog}\n`), catalog)).toEqual([
      'the published reference.md differs from the catalog at line 7: published "", catalog (end of file)',
    ]);
    expect(comparePublished(Buffer.from(""), catalog)).toEqual([
      "the published reference.md is empty",
    ]);
  });

  it("compares bytes, so a changed line ending is a difference", () => {
    const catalog = "# Squeal reference\n";
    expect(comparePublished(Buffer.from("# Squeal reference\r\n"), catalog)).not.toEqual([]);
  });

  it.runIf(published !== undefined)("is this tree's catalog, byte for byte", () => {
    const { catalog, problems } = renderTree(ROOT);
    expect(problems).toEqual([]);
    expect(comparePublished(readFileSync(published as string), catalog as string)).toEqual([]);
  });
});
