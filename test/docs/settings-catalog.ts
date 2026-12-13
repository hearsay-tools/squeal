/**
 * Row 005-168 (spec 005 D6): `reference/repository.json` and
 * `reference/host.json` read and compared with what the loaders take
 * (`settings-discovery.ts`). Pure functions; the test reads the files.
 */
import { isDeepStrictEqual } from "node:util";
import {
  accepted,
  type Discovery,
  type DiscoveryPlan,
  type LeafRule,
  parentOf,
  segmentsBelow,
  shapeLeaves,
  valueAt,
  withKey,
} from "./settings-discovery.js";

export interface SettingEntry {
  readonly name: string;
  readonly description: string;
  readonly default: string;
}

const KEYS = ["name", "description", "default"] as const;

/**
 * Parses one settings file and fails closed: a file with any problem is not
 * compared. One-line text; a description may hold inline code but no table,
 * link, HTML or heading; a name or default holds no Markdown.
 */
export function parseSettings(
  text: string,
): { readonly entries: readonly SettingEntry[] } | { readonly errors: readonly string[] } {
  let parsed: unknown;
  try {
    parsed = JSON.parse(text);
  } catch (error) {
    return { errors: [`not valid JSON (${(error as Error).message})`] };
  }
  if (!Array.isArray(parsed) || parsed.length === 0) {
    return { errors: ["must be a non-empty JSON array of settings"] };
  }
  const seen = new Set<string>();
  const errors = parsed.flatMap((entry: unknown, index) => entryErrors(entry, `[${index}]`, seen));
  return errors.length > 0 ? { errors } : { entries: parsed as SettingEntry[] };
}

function entryErrors(entry: unknown, at: string, seen: Set<string>): string[] {
  if (typeof entry !== "object" || entry === null || Array.isArray(entry)) {
    return [`${at} must be an object`];
  }
  const record = entry as Record<string, unknown>;
  const errors: string[] = [];
  for (const key of Object.keys(record)) {
    if (!(KEYS as readonly string[]).includes(key)) errors.push(`${at} has unknown key "${key}"`);
  }
  for (const key of KEYS) {
    const value = record[key];
    if (typeof value !== "string" || value.trim() === "" || value.trim() !== value) {
      errors.push(`${at}.${key} must be a non-empty string without outer spaces`);
    } else if (/[\r\n]/.test(value)) errors.push(`${at}.${key} must be one line`);
  }
  const { name, description } = record;
  if (typeof name === "string") {
    if (/[\s`]/.test(name))
      errors.push(`${at}.name must be a plain path, got ${JSON.stringify(name)}`);
    if (seen.has(name)) errors.push(`${at}.name repeats ${JSON.stringify(name)}`);
    seen.add(name);
  }
  if (typeof record.default === "string" && record.default.includes("`")) {
    errors.push(`${at}.default must be plain text, got ${JSON.stringify(record.default)}`);
  }
  if (typeof description === "string") errors.push(...descriptionErrors(description, at));
  return errors;
}

/** Inline code is allowed; a table, link, HTML or heading is not. */
function descriptionErrors(description: string, at: string): string[] {
  const prose = description.replace(/`[^`]*`/g, "");
  const errors: string[] = [];
  if (prose.includes("`")) errors.push(`${at}.description has an unclosed code span`);
  if (prose.includes("|")) errors.push(`${at}.description has a table pipe`);
  if (/\]\(|https?:\/\//.test(prose)) errors.push(`${at}.description has a link`);
  if (/<[A-Za-z/!]/.test(prose)) errors.push(`${at}.description has HTML`);
  if (description.startsWith("#")) errors.push(`${at}.description is a heading`);
  return errors;
}

/** What the loader does when a setting is not given. */
export type DefaultFact =
  | { readonly kind: "fixed"; readonly value: unknown }
  | { readonly kind: "unset" }
  | { readonly kind: "required" }
  /** Differs by machine, or by the kind of entry. */
  | { readonly kind: "varies" };

/**
 * Each setting's default. A fixed key's is its value in each `empties`
 * (the loader's result for an empty file, loaded as on different machines);
 * a nested key's is what the leaf keeps of a seed without the key, or
 * `required` when the leaf rejects that seed. A name no seed reaches has no
 * fact, which the comparison reports.
 */
export function defaultFacts(
  plan: DiscoveryPlan,
  discovery: Discovery,
  empties: readonly object[],
): Map<string, DefaultFact> {
  const facts = new Map<string, DefaultFact>();
  const leaves = new Map(shapeLeaves(plan.shape));
  for (const [path] of leaves) {
    const values = empties.map((empty) => valueAt(empty, path.split(".")));
    const [first] = values;
    if (values.some((value) => !isDeepStrictEqual(value, first)))
      facts.set(path, { kind: "varies" });
    else if (first === undefined) facts.set(path, { kind: "unset" });
    else facts.set(path, { kind: "fixed", value: first });
  }
  for (const [name, top] of discovery.topOf) {
    const leaf = leaves.get(top) as LeafRule;
    const parent = parentOf(name);
    const key = name.slice(parent.length + 1);
    const outcomes: DefaultFact[] = [];
    for (const seed of plan.seeds[top] ?? []) {
      const entry = valueAt(seed, segmentsBelow(parent, top));
      if (typeof entry !== "object" || entry === null || Array.isArray(entry)) continue;
      const without = withKey(seed, top, parent, key, undefined);
      const result = leaf(without);
      if (!accepted(result)) {
        outcomes.push({ kind: "required" });
        continue;
      }
      const kept = keptOf(result, without);
      const value = valueAt(kept, segmentsBelow(name, top));
      outcomes.push(value === undefined ? { kind: "unset" } : { kind: "fixed", value });
    }
    const fact = combine(outcomes);
    if (fact !== undefined) facts.set(name, fact);
  }
  return facts;
}

function keptOf(result: unknown, given: unknown): unknown {
  return result !== null && typeof result === "object" && "kept" in result ? result.kept : given;
}

function combine(outcomes: readonly DefaultFact[]): DefaultFact | undefined {
  const [first] = outcomes;
  if (first === undefined) return undefined;
  if (outcomes.some((fact) => fact.kind === "required")) return { kind: "required" };
  return outcomes.every((fact) => isDeepStrictEqual(fact, first)) ? first : { kind: "varies" };
}

function parsesAsJson(text: string): { readonly value: unknown } | null {
  try {
    return { value: JSON.parse(text) };
  } catch {
    return null;
  }
}

/**
 * Every difference between a settings file and the loader, each naming the
 * file to edit: a setting the file lacks, one the loader no longer takes, and
 * a default the loader does not apply.
 */
export function compareSettings(
  file: string,
  entries: readonly SettingEntry[],
  names: readonly string[],
  facts: ReadonlyMap<string, DefaultFact>,
): string[] {
  const problems: string[] = [];
  const documented = new Set(entries.map((entry) => entry.name));
  for (const name of names) {
    if (!documented.has(name)) problems.push(`${file}: missing "${name}"; add an entry for it`);
  }
  for (const { name, default: text } of entries) {
    if (!names.includes(name)) {
      problems.push(`${file}: stale "${name}"; the loader takes no such setting, remove it`);
      continue;
    }
    const fact = facts.get(name);
    const json = parsesAsJson(text);
    const at = `${file}: "${name}" default ${JSON.stringify(text)}`;
    if (fact === undefined) problems.push(`${at} cannot be checked: no seed reaches it`);
    else if (fact.kind === "fixed") {
      if (json === null || !isDeepStrictEqual(json.value, fact.value)) {
        problems.push(`${at} is not the loader's default, ${JSON.stringify(fact.value)}`);
      }
    } else if (fact.kind === "required") {
      if (!text.startsWith("required")) {
        problems.push(`${at} must start with "required": the loader rejects an entry without it`);
      }
    } else if (json !== null) {
      const why =
        fact.kind === "unset" ? "the loader leaves it unset" : "it is not one fixed value";
      problems.push(`${at} is a JSON value, but ${why}; describe it in words`);
    }
  }
  return problems;
}
