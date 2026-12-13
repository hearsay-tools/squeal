/**
 * Row 005-168 (spec 005 D6): `reference/repository.json` and
 * `reference/host.json` read and compared with what the loaders take
 * (`settings-discovery.ts`). Pure functions; the test reads the files.
 */

import { isDeepStrictEqual } from "node:util";
import type { Setting as SettingEntry } from "../../scripts/reference-format.js";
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
