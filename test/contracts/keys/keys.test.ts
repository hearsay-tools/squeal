import { mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import { statMs } from "./core-vectors.js";
import { generateKeyVectors, VECTORS_FILE, vectorsText } from "./generate.js";

/*
 * Spec 032 D4: the vectors in `vectors.jsonl` are what the TypeScript key
 * functions give now. A change that moves any output fails here until the
 * file is rewritten (`pnpm exec tsx test/contracts/keys/generate.ts --write`),
 * and the rewrite then fails the Rust job until `squeal-keys` follows.
 */

/** Each function `research/frozen-store-and-keys.md` 3 lists, by the vector kind that pins it. */
const LISTED_KINDS = [
  "environmentHash",
  "environmentRecord",
  "checkKey",
  "keyFromSegments",
  "encodeSegment",
  "runtimeIdentity",
  "blobHash",
  "namesHash",
  "constant", // ABSENT_LISTING
  "gitEntryByKind",
  "corpusKey", // installedDependencies over a written tree, dependencyKeys
  "lintKey",
  "createLintKeyer",
  "programSegment",
  "lintEnvironment", // the lint pass's environmentOf
  "lintFingerprint",
  "lineHash",
  "describeFailure",
  "walkHash",
  "walkView",
  "worktreeId",
  "cloneId",
  "compare",
  "statMs",
  "bodyHash",
  "failureText", // storeFailureText
];

const kindAndName = (line: string | undefined) => {
  if (line === undefined) return "(no line)";
  const { kind, name } = JSON.parse(line) as { kind?: string; name?: string };
  return kind === undefined ? "the header" : `${kind} "${name}"`;
};

describe("golden key vectors (spec 032 D4)", () => {
  const scratch = mkdtempSync(join(tmpdir(), "squeal-key-vectors-test-"));
  afterAll(() => rmSync(scratch, { recursive: true, force: true }));

  it("vectors.jsonl is what the TypeScript key functions give now", async () => {
    const generated = await generateKeyVectors();
    const stored = readFileSync(VECTORS_FILE, "utf8");
    if (stored !== vectorsText(generated)) {
      const lines = stored.split("\n");
      const differing = generated
        .map((line, i) => (line === lines[i] ? null : kindAndName(line)))
        .filter((d) => d !== null);
      const counts = `${lines.length - 1} stored lines, ${generated.length} generated`;
      expect.fail(
        `vectors.jsonl differs from the TypeScript key functions (${counts}); differing: ` +
          `${differing.slice(0, 10).join(", ") || "only lines past the generated ones"}. ` +
          "Rewrite it with `pnpm exec tsx test/contracts/keys/generate.ts --write` only for a " +
          "deliberate change (spec 032 D3), and add a rust-parity row.",
      );
    }
  }, 60_000);

  it("pins every key function the research lists", () => {
    const kinds = new Set(
      readFileSync(VECTORS_FILE, "utf8")
        .trimEnd()
        .split("\n")
        .slice(1)
        .map((line) => (JSON.parse(line) as { kind: string }).kind),
    );
    expect(LISTED_KINDS.filter((kind) => !kinds.has(kind))).toEqual([]);
    expect([...kinds].filter((kind) => !LISTED_KINDS.includes(kind))).toEqual([]);
  });

  it("states the f64 stat-time formula Node's own stat gives", () => {
    const path = join(scratch, "stat");
    writeFileSync(path, "x");
    const exact = statSync(path, { bigint: true });
    const plain = statSync(path);
    const ms = (ns: bigint) => statMs(Number(ns / 1_000_000_000n), Number(ns % 1_000_000_000n));
    expect(ms(exact.mtimeNs)).toBe(plain.mtimeMs);
    expect(ms(exact.ctimeNs)).toBe(plain.ctimeMs);
  });
});
