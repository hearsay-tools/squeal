import { realpathSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

/*
 * Spec 032 D10: `squeal code` sorts paths and decision words with
 * `localeCompare`, so the Rust port's collator must order path-like strings
 * as Node's ICU does. `collation-<locale>.txt` holds a fixed corpus in the
 * order `Intl.Collator(locale).compare` gives: one string per line as JSON,
 * after `<` when it sorts after the line above and `=` when it ties with it.
 * `collation.test.ts` regenerates the files and fails on any difference;
 * `squeal-code`'s `tests/collation.rs` checks each adjacent pair. Rewrite with
 * `pnpm exec tsx test/contracts/cli/collation.ts --write`.
 */

/** The locales the corpus is ordered in: the default one (`C`, `en-US`, the root order) and one tailoring. */
export const COLLATION_LOCALES = ["en-US", "pl-PL"] as const;

/** The file holding the corpus ordered in `locale`. */
export function collationFile(locale: string): string {
  return fileURLToPath(new URL(`collation-${locale}.txt`, import.meta.url));
}

/** Strings chosen by hand: the edges a path sort meets. */
const CHOSEN = [
  "",
  " ",
  "a",
  "A",
  "a.ts",
  "A.ts",
  "a-b",
  "a_b",
  "a/b",
  "a b",
  "a.b",
  "ab",
  "aB",
  "src/index.ts",
  "src/Index.ts",
  "src/index.test.ts",
  "src/index-test.ts",
  "src/index_test.ts",
  "src10",
  "src2",
  "src/10.ts",
  "src/9.ts",
  "10",
  "9",
  "09",
  ".hidden",
  "-x",
  "_x",
  "~x",
  "@scope/pkg",
  "#private",
  "$var",
  "é",
  "é",
  "É",
  "s",
  "ś",
  "ss",
  "ß",
  "t",
  "z",
  "ź",
  "ż",
  "l",
  "ł",
  "Ł",
  "o",
  "ó",
  "ö",
  "å",
  "æ",
  "ø",
  "ı",
  "İ",
  "Ω",
  "日本",
  "\u{1f600}",
  "a\u0000b",
  "a\tb",
];

const WORDS = [
  "src",
  "lib",
  "test",
  "Tests",
  "core",
  "Core",
  "index",
  "README",
  "readme",
  "store",
  "code",
  "squeal",
  "a",
  "b",
  "Z",
  "zeta",
  "alpha",
  "Alpha",
  "beta",
  "x1",
  "x10",
  "x2",
  "v0",
  "2024",
  "007",
  "łódź",
  "żółw",
  "ścieżka",
  "café",
  "café",
  "naïve",
  "straße",
  "ångström",
  "Öl",
  "été",
  "日本",
  "дом",
  "αβ",
];

const SEPARATORS = ["/", "/", "/", "-", "_", ".", " ", ""];
const SUFFIXES = [".ts", ".tsx", ".js", ".mjs", ".rs", ".py", ".test.ts", ".d.ts", "", ""];

/** A fixed pseudo-random stream (mulberry32), so the corpus is the same on every run. */
function stream(seed: number): () => number {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = state;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** The corpus: the chosen strings and generated paths, 1,200 distinct strings. */
export function collationCorpus(): string[] {
  const next = stream(32);
  const pick = <T>(from: readonly T[]): T => from[Math.floor(next() * from.length)] as T;
  const corpus = new Set(CHOSEN);
  while (corpus.size < 1200) {
    const parts = 1 + Math.floor(next() * 4);
    let path = pick(WORDS);
    for (let i = 1; i < parts; i++) path += pick(SEPARATORS) + pick(WORDS);
    corpus.add(path + pick(SUFFIXES));
  }
  return [...corpus];
}

/** The corpus ordered in `locale`, as the file's lines. */
export function collationLines(locale: string): string[] {
  const { compare } = new Intl.Collator(locale);
  const sorted = collationCorpus().sort((a, b) => compare(a, b) || (a < b ? -1 : a > b ? 1 : 0));
  return sorted.map((s, i) => {
    const sign = i === 0 ? "<" : compare(sorted[i - 1] as string, s) === 0 ? "=" : "<";
    return `${sign} ${JSON.stringify(s)}`;
  });
}

/** The file's text for `lines`. */
export function collationText(lines: readonly string[]): string {
  return `${lines.join("\n")}\n`;
}

const invoked = process.argv[1] === undefined ? "" : realpathSync(process.argv[1]);
if (invoked === fileURLToPath(import.meta.url)) {
  for (const locale of COLLATION_LOCALES) {
    const lines = collationLines(locale);
    if (process.argv.includes("--write")) {
      writeFileSync(collationFile(locale), collationText(lines));
      console.log(`wrote ${lines.length} strings to test/contracts/cli/collation-${locale}.txt`);
    } else {
      process.stdout.write(collationText(lines));
    }
  }
}
