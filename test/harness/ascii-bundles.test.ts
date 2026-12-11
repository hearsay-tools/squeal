import { execFileSync } from "node:child_process";
import { mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { build, type Metafile } from "esbuild";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { asciiOnly, escapeRegExp } from "../../src/harness/ascii.js";
import { bundleOptions } from "../../src/harness/claude-code/build.js";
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

describe("a bundle esbuild wrote", () => {
  let outdir: string;
  let metafile: Metafile;
  beforeAll(async () => {
    outdir = mkdtempSync(join(tmpdir(), "squeal-ascii-bundle-"));
    const result = await build(bundleOptions(outdir));
    metafile = result.metafile as Metafile;
    observeMetafile(metafile);
  }, BUILD.timeout);
  afterAll(() => rmSync(outdir, { recursive: true, force: true }));

  it("holds no byte above 127, the daemon's CLI and threads included", () => {
    const bundles = readdirSync(outdir, { recursive: true, withFileTypes: true })
      .filter((e) => e.isFile() && e.name.endsWith(".mjs"))
      .map((e) => join(e.parentPath, e.name).slice(outdir.length + 1))
      .sort();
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

  it("is the same under `write: false`", BUILD, async () => {
    const result = await build({ ...bundleOptions(outdir), write: false });
    const cli = result.outputFiles?.find((f) => f.path.endsWith("cli/squeal.mjs"));
    expect(cli?.text).toBe(readFileSync(join(outdir, "cli/squeal.mjs"), "utf8"));
    expect(Buffer.from(cli?.contents ?? []).every((b) => b < 128)).toBe(true);
  });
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
