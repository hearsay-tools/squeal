import { execFileSync } from "node:child_process";
import { mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { buildSync, type Metafile } from "esbuild";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { asciiBundles, asciiOnly, escapeRegExp } from "../../src/harness/ascii.js";
import { buildDist, REPO_ROOT } from "../../src/harness/build.js";
import { bundleOptions, CLAUDE_CODE_PLUGIN } from "../../src/harness/claude-code/build.js";
import { observeMetafile } from "../helpers/build-inputs.js";

/*
 * Spec 025 D20 (row 025-57): every bundle holds only ASCII, so V8 keeps the
 * daemon's 6 MB source at one byte a character instead of two.
 */

/** For tests that run esbuild over every bundle: the full suite runs several at once. */
const BUILD = { timeout: 60_000 };

/** The first byte above 127 in `bytes`, with the text around it, or `null`. */
function firstHighByte(bytes: Buffer): string | null {
  const at = bytes.findIndex((b) => b > 127);
  if (at === -1) return null;
  return bytes.subarray(Math.max(0, at - 60), at + 20).toString("utf8");
}

/** The `.mjs` files under `dir`, relative and sorted. */
function bundlesIn(dir: string): string[] {
  return readdirSync(dir, { recursive: true, withFileTypes: true })
    .filter((e) => e.isFile() && e.name.endsWith(".mjs"))
    .map((e) => join(e.parentPath, e.name).slice(dir.length + 1))
    .sort();
}

describe("a plugin's bundles as its build writes them", () => {
  let outdir: string;
  let metafile: Metafile;
  beforeAll(async () => {
    outdir = mkdtempSync(join(tmpdir(), "squeal-ascii-bundle-"));
    metafile = await buildDist(CLAUDE_CODE_PLUGIN, outdir);
    observeMetafile(metafile);
  }, BUILD.timeout);
  afterAll(() => rmSync(outdir, { recursive: true, force: true }));

  it("holds no byte above 127, the daemon's CLI and threads included", () => {
    const bundles = bundlesIn(outdir);
    for (const daemon of ["cli/squeal.mjs", "cli/front-desk.mjs", "cli/store-relay.mjs"]) {
      expect(bundles).toContain(daemon);
    }
    for (const bundle of bundles) {
      expect(firstHighByte(readFileSync(join(outdir, bundle))), bundle).toBeNull();
    }
  });

  it("still runs: the CLI prints its version", () => {
    const out = execFileSync(process.execPath, [join(outdir, "cli/squeal.mjs"), "--version"], {
      cwd: outdir,
      encoding: "utf8",
    });
    expect(out.trim()).toMatch(/^\d+\.\d+\.\d+/);
  });

  it(
    "are the same from `buildSync`, which takes no esbuild plugin (review 0.1.788, B3)",
    BUILD,
    () => {
      const syncDir = mkdtempSync(join(tmpdir(), "squeal-ascii-sync-"));
      try {
        const result = buildSync({ ...bundleOptions(syncDir), metafile: true });
        asciiBundles(result.metafile as Metafile, REPO_ROOT);
        const bundles = bundlesIn(syncDir);
        expect(bundles).toContain("cli/squeal.mjs");
        for (const bundle of bundles) {
          const same = readFileSync(join(syncDir, bundle)).equals(
            readFileSync(join(outdir, bundle)),
          );
          expect(same, bundle).toBe(true);
        }
      } finally {
        rmSync(syncDir, { recursive: true, force: true });
      }
    },
  );
});

describe("asciiOnly", () => {
  it("returns ASCII code as it is", () => {
    const code = "export const a = /x/g; // plain\n";
    expect(asciiOnly(code)).toBe(code);
  });

  it("escapes comments, line and block", () => {
    const code = "// a — b\n/* “q” \u{1F600} */\nexport const a = 1;\n";
    expect(asciiOnly(code)).toBe(
      "// a \\u2014 b\n/* \\u201Cq\\u201D \\uD83D\\uDE00 */\nexport const a = 1;\n",
    );
  });

  it("escapes regular expression literals so they match exactly as before", () => {
    const sources = [
      "/^﻿/",
      '/"[^"]*(?:"|$)|“[^”]*(?:”|$)/g',
      "/[,;:\\-–—]$/",
      "/\\b(?:don['’]t)/",
      "/\u{1F600}+/u",
      "/[\u{1F600}]/u",
      "/\u{1F600}/",
      "/\\é/",
      "/\\\\é/",
    ];
    const samples = [
      "﻿a",
      "a “quoted” b",
      "line –",
      "line —",
      "don’t",
      "\u{1F600}\u{1F600}",
      "é",
      "\\é",
      "plain",
    ];
    for (const source of sources) {
      const escaped = escapeRegExp(source);
      expect(/[\u0080-\u{10FFFF}]/u.test(escaped), source).toBe(false);
      const before = new Function(`return ${source};`)() as RegExp;
      const after = new Function(`return ${escaped};`)() as RegExp;
      for (const sample of samples) {
        expect(sample.match(after), `${source} on ${sample}`).toEqual(sample.match(before));
      }
      // Inside a module, through the whole pass.
      expect(asciiOnly(`export const r = ${source};\n`)).toBe(`export const r = ${escaped};\n`);
    }
  });

  it("leaves a division alone and escapes only the regular expression after it", () => {
    const code = "export const f = (a, b) => a / b / /—/.source.length;\n";
    expect(asciiOnly(code)).toBe("export const f = (a, b) => a / b / /\\u2014/.source.length;\n");
  });

  it("fails naming the line of a character it cannot escape", () => {
    // `String.raw`'s text is its value: esbuild keeps it, and so must this pass.
    const code = "export const a = 1;\nexport const b = String.raw`—`;\n";
    expect(() => asciiOnly(code, "cli/x.mjs")).toThrow(/^cli\/x\.mjs:2: U\+2014 /);
  });
});
