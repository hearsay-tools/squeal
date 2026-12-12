/**
 * Row 005-165 (spec 005 D6): the published site's machine index of settings,
 * commands and examples, `docs-contract.json`, compared with this checkout.
 * Pure functions: the test file reads the shapes from the real loaders and
 * the contract from `SQUEAL_DOCS_CONTRACT`; nothing here reaches the network
 * or runs a command named by the data.
 */

/** The schema this checker reads. Another number fails closed. */
export const CONTRACT_SCHEMA = 1;

export const EXAMPLE_KINDS = ["repository", "host", "pools"] as const;
export type ExampleKind = (typeof EXAMPLE_KINDS)[number];

export interface ContractExample {
  /** Where the snippet is published, for example `cookbook.md#vitest`. */
  readonly source: string;
  readonly kind: ExampleKind;
  readonly config: Readonly<Record<string, unknown>>;
}

export interface DocsContract {
  readonly schema: 1;
  /** Informational: the release the site documents. Not compared with this checkout. */
  readonly version: string;
  /** Leaf paths of `squeal.config.json`. */
  readonly repository: readonly string[];
  /** Leaf paths of the user-level `config.json`. */
  readonly host: readonly string[];
  /** Public command families of `squeal --help`. */
  readonly commands: readonly string[];
  readonly examples: readonly ContractExample[];
}

const KEYS = ["schema", "version", "repository", "host", "commands", "examples"] as const;
const LISTS = ["repository", "host", "commands"] as const;
const EXAMPLE_KEYS = ["source", "kind", "config"] as const;

/** Commands the help prints that only Squeal itself starts (the brief). */
export const PRIVATE_COMMANDS: readonly string[] = ["daemon", "runner-host", "codex-runtime"];

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/**
 * Parses the contract's text and fails closed: every problem is named, and
 * a contract with one is not compared at all.
 */
export function parseContract(
  text: string,
): { readonly contract: DocsContract } | { readonly errors: readonly string[] } {
  let parsed: unknown;
  try {
    parsed = JSON.parse(text);
  } catch (error) {
    return { errors: [`not valid JSON (${(error as Error).message})`] };
  }
  if (!isObject(parsed)) return { errors: ["must be a JSON object"] };
  const errors: string[] = [];
  for (const key of Object.keys(parsed)) {
    if (!(KEYS as readonly string[]).includes(key)) errors.push(`unknown key "${key}"`);
  }
  if (parsed.schema !== CONTRACT_SCHEMA) {
    errors.push(`"schema" must be ${CONTRACT_SCHEMA}, got ${JSON.stringify(parsed.schema)}`);
  }
  if (typeof parsed.version !== "string" || parsed.version === "") {
    errors.push(`"version" must be a non-empty string, got ${JSON.stringify(parsed.version)}`);
  }
  for (const key of LISTS) errors.push(...nameListErrors(key, parsed[key]));
  if (!Array.isArray(parsed.examples) || parsed.examples.length === 0) {
    errors.push(`"examples" must be a non-empty array, got ${JSON.stringify(parsed.examples)}`);
  } else {
    parsed.examples.forEach((example, index) => {
      errors.push(...exampleErrors(`examples[${index}]`, example));
    });
  }
  return errors.length > 0 ? { errors } : { contract: parsed as unknown as DocsContract };
}

function nameListErrors(key: string, value: unknown): string[] {
  if (!Array.isArray(value) || value.length === 0) {
    return [`"${key}" must be a non-empty array of names`];
  }
  const errors: string[] = [];
  const seen = new Set<unknown>();
  value.forEach((name, index) => {
    if (typeof name !== "string" || name.trim() !== name || name === "") {
      errors.push(`"${key}[${index}]" must be a non-empty name, got ${JSON.stringify(name)}`);
    } else if (seen.has(name)) {
      errors.push(`"${key}[${index}]" repeats ${JSON.stringify(name)}`);
    }
    seen.add(name);
  });
  return errors;
}

function exampleErrors(at: string, example: unknown): string[] {
  if (!isObject(example)) return [`"${at}" must be an object`];
  const errors: string[] = [];
  for (const key of Object.keys(example)) {
    if (!(EXAMPLE_KEYS as readonly string[]).includes(key)) {
      errors.push(`"${at}" has unknown key "${key}"`);
    }
  }
  if (typeof example.source !== "string" || example.source === "") {
    errors.push(`"${at}.source" must be a non-empty string`);
  }
  if (!(EXAMPLE_KINDS as readonly unknown[]).includes(example.kind)) {
    const kinds = EXAMPLE_KINDS.map((kind) => `"${kind}"`).join(", ");
    errors.push(`"${at}.kind" must be one of ${kinds}, got ${JSON.stringify(example.kind)}`);
  }
  if (!isObject(example.config)) errors.push(`"${at}.config" must be a JSON object`);
  return errors;
}

/**
 * The dotted leaf paths of a loader's shape (`src/core/daemon/config-file.ts`
 * `Shape`): a function is a leaf, an object nests.
 */
export function leafPaths(shape: object, prefix = ""): string[] {
  const paths: string[] = [];
  for (const [key, rule] of Object.entries(shape)) {
    if (typeof rule === "function") paths.push(`${prefix}${key}`);
    else if (isObject(rule)) paths.push(...leafPaths(rule, `${prefix}${key}.`));
    else throw new Error(`shape entry "${prefix}${key}" is neither a leaf nor a shape`);
  }
  return paths.sort();
}

/**
 * The command families `squeal --help` prints: the first word of each usage
 * line, without the options and `PRIVATE_COMMANDS`.
 */
export function helpFamilies(help: string): string[] {
  const families = new Set<string>();
  for (const line of help.split("\n")) {
    const word = /^ {2}squeal ([a-z][a-z0-9-]*)\b/.exec(line)?.[1];
    if (word !== undefined && !PRIVATE_COMMANDS.includes(word)) families.add(word);
  }
  return [...families].sort();
}

/** One list's drift: what this checkout has that the site lacks, and the reverse. */
export interface NameDrift {
  readonly list: (typeof LISTS)[number];
  /** In this checkout, not on the site. */
  readonly missing: readonly string[];
  /** On the site, not in this checkout. */
  readonly stale: readonly string[];
}

export type LocalNames = Readonly<Record<(typeof LISTS)[number], readonly string[]>>;

/** Exact set comparison of each name list. Only lists that differ are returned. */
export function compareNames(contract: DocsContract, local: LocalNames): NameDrift[] {
  const drift: NameDrift[] = [];
  for (const list of LISTS) {
    const site = new Set(contract[list]);
    const here = new Set(local[list]);
    const missing = [...here].filter((name) => !site.has(name)).sort();
    const stale = [...site].filter((name) => !here.has(name)).sort();
    if (missing.length > 0 || stale.length > 0) drift.push({ list, missing, stale });
  }
  return drift;
}

/** An example a real loader does not take as it is. */
export interface RejectedExample {
  readonly source: string;
  readonly kind: ExampleKind;
  readonly problems: readonly string[];
}

/** Loads one example's config in a fixture of its own and returns its problems. */
export type ExampleLoader = (config: Readonly<Record<string, unknown>>) => readonly string[];

export function checkExamples(
  examples: readonly ContractExample[],
  loaders: Readonly<Record<ExampleKind, ExampleLoader>>,
): RejectedExample[] {
  const rejected: RejectedExample[] = [];
  for (const { source, kind, config } of examples) {
    const problems = loaders[kind](config);
    if (problems.length > 0) rejected.push({ source, kind, problems });
  }
  return rejected;
}

/** The report a failed comparison prints: each drift and rejected example with its location. */
export function describeDrift(
  drift: readonly NameDrift[],
  rejected: readonly RejectedExample[],
): string {
  const lines: string[] = [];
  for (const { list, missing, stale } of drift) {
    if (missing.length > 0) lines.push(`${list}: missing on the site: ${missing.join(", ")}`);
    if (stale.length > 0) lines.push(`${list}: stale on the site: ${stale.join(", ")}`);
  }
  for (const { source, kind, problems } of rejected) {
    lines.push(`example ${source} (${kind}) rejected: ${problems.join("; ")}`);
  }
  return lines.join("\n");
}
