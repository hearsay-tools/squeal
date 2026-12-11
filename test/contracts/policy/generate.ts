import {
  chmodSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { loadPolicy, POLICY_FILE } from "../../../src/core/daemon/policy.js";
import { configProblemsOf } from "../../../src/core/status/config-problems.js";
import { ignoredConfigOf } from "../../../src/core/status/ignored-config.js";
import { vitestExcluded } from "../../../src/core/status/snapshot.js";
import type { AbsolutePath } from "../../../src/core/types/common.js";
import { fileCases } from "./cases-files.js";
import { keyCases } from "./cases-keys.js";
import { listCases } from "./cases-lists.js";

/*
 * Spec 032 Wave 2b, row 032-11: `cases.jsonl`, what TypeScript's policy loader
 * gives for each case, which `squeal-policy` must reproduce
 * (`rust/crates/squeal-policy/tests/contract.rs`). `policy.test.ts` regenerates
 * the lines and fails on any difference; after a deliberate change, rewrite the
 * file with `pnpm exec tsx test/contracts/policy/generate.ts --write`.
 */

export const CASES_FILE = fileURLToPath(new URL("cases.jsonl", import.meta.url));

/** What sits at `squeal.config.json`. */
export type FileSpec =
  | { readonly kind: "text"; readonly text: string }
  | { readonly kind: "bytes"; readonly hex: string }
  | { readonly kind: "missing" }
  | { readonly kind: "directory" }
  | { readonly kind: "unreadable"; readonly text: string }
  | { readonly kind: "loop" };

export interface PolicyCase {
  /**
   * `defaults`: the whole policy of a root with no file; `load`: `loadPolicy`
   * and `configProblemsOf`; `ignoredConfig`; `vitestExcluded`.
   */
  readonly kind: "defaults" | "load" | "ignoredConfig" | "vitestExcluded";
  readonly name: string;
  readonly file: FileSpec;
  /** Other files at the root, by name; `null` makes a directory. */
  readonly files?: Readonly<Record<string, string | null>>;
  /** `ignoredConfig`: the live daemon's version, and this runtime's. */
  readonly daemon?: string | null;
  readonly own?: string;
}

/** The file `value` written as `JSON.stringify` writes it, two spaces. */
export function json(value: unknown): FileSpec {
  return { kind: "text", text: JSON.stringify(value, null, 2) };
}

export function text(raw: string): FileSpec {
  return { kind: "text", text: raw };
}

/** `ROOT`: where each case's worktree root stands in the golden text. */
const ROOT = "<root>";

function writeCase(root: string, c: PolicyCase): void {
  const path = join(root, POLICY_FILE);
  const { file } = c;
  if (file.kind === "text" || file.kind === "unreadable") writeFileSync(path, file.text);
  if (file.kind === "bytes") writeFileSync(path, Buffer.from(file.hex, "hex"));
  if (file.kind === "directory") mkdirSync(path);
  if (file.kind === "loop") symlinkSync(POLICY_FILE, path);
  if (file.kind === "unreadable") {
    chmodSync(path, 0o000);
    let readable = true;
    try {
      readFileSync(path);
    } catch {
      readable = false;
    }
    if (readable) throw new Error(`${c.name}: a mode-000 file is readable here (root?)`);
  }
  for (const [name, content] of Object.entries(c.files ?? {})) {
    if (content === null) mkdirSync(join(root, name));
    else writeFileSync(join(root, name), content);
  }
}

/**
 * The settled policy's top-level keys whose JSON differs from `defaults`, in
 * the policy's order; the `defaults` line pins the rest.
 */
function changed(policy: object, defaults: object): Record<string, unknown> {
  const before = defaults as Record<string, unknown>;
  return Object.fromEntries(
    Object.entries(policy).filter(([key, v]) => JSON.stringify(v) !== JSON.stringify(before[key])),
  );
}

function output(root: AbsolutePath, c: PolicyCase, defaults: object): unknown {
  switch (c.kind) {
    case "defaults":
      return loadPolicy(root).policy;
    case "load": {
      const loaded = loadPolicy(root);
      return {
        changed: changed(loaded.policy, defaults),
        problems: loaded.problems,
        unparsed: loaded.unparsed === true,
        unknownKeys: loaded.unknownKeys ?? [],
        ...configProblemsOf(root),
      };
    }
    case "ignoredConfig":
      return ignoredConfigOf(root, c.daemon ?? null, c.own);
    case "vitestExcluded":
      return vitestExcluded(root);
  }
}

/** The lines of `cases.jsonl`, each without its newline. */
export function generatePolicyCases(): string[] {
  const scratch = mkdtempSync(join(tmpdir(), "squeal-policy-cases-"));
  const cases: PolicyCase[] = [
    { kind: "defaults", name: "a root with no squeal.config.json", file: { kind: "missing" } },
    ...keyCases(),
    ...listCases(),
    ...fileCases(),
  ];
  const names = new Set(cases.map((c) => `${c.kind} ${c.name}`));
  if (names.size !== cases.length) throw new Error("two cases share a kind and name");
  try {
    const empty = join(scratch, "defaults") as AbsolutePath;
    mkdirSync(empty);
    const defaults = loadPolicy(empty).policy;
    return cases.map((c, i) => {
      const root = join(scratch, String(i)) as AbsolutePath;
      mkdirSync(root);
      writeCase(root, c);
      const { kind, name, ...input } = c;
      const line = JSON.stringify({ kind, name, input, output: output(root, c, defaults) });
      if (c.file.kind === "unreadable") chmodSync(join(root, POLICY_FILE), 0o600);
      return line.replaceAll(root, ROOT);
    });
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}

/** The file's text for `lines`. */
export function casesText(lines: readonly string[]): string {
  return `${lines.join("\n")}\n`;
}

const invoked = process.argv[1] === undefined ? "" : realpathSync(process.argv[1]);
if (invoked === fileURLToPath(import.meta.url)) {
  const lines = generatePolicyCases();
  if (process.argv.includes("--write")) {
    writeFileSync(CASES_FILE, casesText(lines));
    console.log(`wrote ${lines.length} cases to test/contracts/policy/cases.jsonl`);
  } else {
    process.stdout.write(casesText(lines));
  }
}
