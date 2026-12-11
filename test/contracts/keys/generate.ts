import { mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { COUNTER_VERSION } from "../../../src/core/code/count/index.js";
import { COVERAGE_RECORD_VERSION } from "../../../src/core/code/coverage/record.js";
import { KEY_FORMAT_VERSION } from "../../../src/core/keys/key-format.js";
import { coreVectors } from "./core-vectors.js";
import { corpusVectors } from "./corpus-vectors.js";
import { failureVectors } from "./failure-vectors.js";
import { lintVectors } from "./lint-vectors.js";

/*
 * Spec 032 D4: `vectors.jsonl`, the golden key vectors a Rust port of the key
 * functions must reproduce. The first line is the header, each further line
 * one vector. `keys.test.ts` regenerates them and fails on any difference;
 * after a deliberate change, rewrite the file with
 * `pnpm exec tsx test/contracts/keys/generate.ts --write`.
 */

export const VECTORS_FILE = fileURLToPath(new URL("vectors.jsonl", import.meta.url));

const SRC = fileURLToPath(new URL("../../../src/", import.meta.url));

/**
 * Encoding tags the keys hold that `src/` keeps unexported, read from the
 * declaring source line, so a raised tag moves the header as well as the outputs.
 */
const SOURCE_TAGS: readonly (readonly [file: string, name: string])[] = [
  ["core/keys/environment-hash.ts", "ENVIRONMENT_ENCODING"],
  ["core/keys/check-key.ts", "KEY_ENCODING"],
  ["core/keys/check-key.ts", "LISTED_ON_DISK"],
  ["core/keys/environment.ts", "INSTALLED_ENCODING"],
  ["core/keys/dependencies.ts", "SCOPED_ENCODING"],
  ["core/keys/dependencies.ts", "PACKAGES_ENCODING"],
  ["core/keys/hidden-lockfile.ts", "PACKAGE_FOLDERS_ENCODING"],
  ["core/keys/pnpm-install.ts", "PACKAGE_FOLDERS_ENCODING"],
  ["core/lint/pass/keys.ts", "LINT_KEY"],
  ["core/scheduler/walk-view.ts", "VIEW_ENCODING"],
];

function sourceTag(file: string, name: string): string {
  const text = readFileSync(join(SRC, file), "utf8");
  const match = new RegExp(`^const ${name} = "([^"]*)";$`, "m").exec(text);
  if (match?.[1] === undefined) throw new Error(`src/${file}: no \`const ${name} = "...";\` line`);
  return match[1];
}

function header(): string {
  const tags = Object.fromEntries(
    SOURCE_TAGS.map(([file, name]) => [
      `${file.replace(/^core\/|\.ts$/g, "")}#${name}`,
      sourceTag(file, name),
    ]),
  );
  return JSON.stringify({
    contract: "squeal-keys",
    keyFormat: KEY_FORMAT_VERSION,
    encodings: { COUNTER_VERSION, COVERAGE_RECORD_VERSION, ...tags },
  });
}

/** The lines of `vectors.jsonl`, header first, each without its newline. */
export async function generateKeyVectors(): Promise<string[]> {
  const scratch = mkdtempSync(join(tmpdir(), "squeal-key-vectors-"));
  try {
    const vectors = [
      ...coreVectors(scratch),
      ...(await corpusVectors(scratch)),
      ...lintVectors(scratch),
      ...failureVectors(),
    ];
    return [header(), ...vectors.map((v) => JSON.stringify(v))];
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}

/** The file's text for `lines`. */
export function vectorsText(lines: readonly string[]): string {
  return `${lines.join("\n")}\n`;
}

const invoked = process.argv[1] === undefined ? "" : realpathSync(process.argv[1]);
if (invoked === fileURLToPath(import.meta.url)) {
  const lines = await generateKeyVectors();
  if (process.argv.includes("--write")) {
    writeFileSync(VECTORS_FILE, vectorsText(lines));
    console.log(`wrote ${lines.length - 1} vectors to test/contracts/keys/vectors.jsonl`);
  } else {
    process.stdout.write(vectorsText(lines));
  }
}
