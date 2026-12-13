/**
 * Row 005-169 (spec 005 D6, `tasks/wave-48.md`): what the user's
 * `pools.json` accepts, read from its own validators, not restated here.
 *
 * Each `Context` is one place in the file where a set of keys is checked
 * (a pool of one provider, a provider's `providerConfig`, a stacked entry,
 * ...). A key is accepted when the context's validator takes a valid base
 * value with that key added; the keys tried are every word of the remote
 * settings' source and every key the validator reads. `Scope` maps a
 * reference name prefix such as `pools.<name>.` to the contexts it
 * documents; `pools-scopes.ts` builds them for `pools.json`. Detection
 * boundaries: `docs/specifications/005-agent-adoption/tasks/005-169/notes.md`.
 */
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { isDeepStrictEqual } from "node:util";
import { LANE_DEFAULTS } from "../../src/core/runner-host/remote/settings.js";

export const POOLS_REFERENCE = "reference/pools.json";
const HERE = "test/docs/pools-inventory.ts";
/** Where the bases and refused keys of `pools.json` are written. */
const BASES = "test/docs/pools-scopes.ts";

export type Value = Readonly<Record<string, unknown>>;

export interface Context {
  readonly id: string;
  /** Valid values; each key a base holds is accepted. */
  readonly bases: readonly Value[];
  /** The validator's first problem with `value`, or `null`. */
  readonly check: (value: Value) => string | null;
  /** Keys known to the validator that it refuses here, each with its own problem. */
  readonly refused?: readonly string[];
  /** The value the loader makes of `base`, once per way it can fill defaults. */
  readonly observe?: (base: Value) => readonly Value[];
  /** Fixed keys, when the context is not probed (the top level, from the loader's shape). */
  readonly keys?: readonly string[];
  /** Reference prefixes that also document this context's keys. */
  readonly coveredBy?: readonly string[];
}

export interface Scope {
  /** The reference name before the key, such as `pools.<name>.`. */
  readonly prefix: string;
  readonly contexts: readonly Context[];
  /** A name under the prefix must be accepted by every context, not some. */
  readonly every?: boolean;
}

/** Names of dynamic map keys: documented, never probed. */
export const DYNAMIC = ["pools.<name>", "repositories.<key>"] as const;

/** Values tried beside `undefined` when the validator rejects a known key left unset. */
const PROBE_SAMPLES: Readonly<Record<string, readonly unknown[]>> = {
  node: [LANE_DEFAULTS.node],
  cache: [LANE_DEFAULTS.cache],
  enabled: [true],
  maxWriteMs: [10],
  onSlowDisk: ["warn"],
};

const samplesOf = (key: string): readonly unknown[] =>
  Object.hasOwn(PROBE_SAMPLES, key) ? (PROBE_SAMPLES[key] ?? []) : [];

const SENTINEL = "squealNoSuchKey";

/** Every identifier-like word of the remote settings' source: the keys a validator may accept. */
export function sourceCandidates(root: string): string[] {
  const dir = join(root, "src/core/runner-host/remote");
  const files = [join(dir, "settings.ts"), join(dir, "pools.ts"), ...walk(join(dir, "providers"))];
  const words = new Set<string>();
  for (const file of files) {
    for (const word of readFileSync(file, "utf8").match(/[A-Za-z][A-Za-z0-9]*/g) ?? [])
      words.add(word);
  }
  if (files.length < 10 || words.size < 500) {
    throw new Error(
      `${HERE}: only ${files.length} files and ${words.size} words under ${dir}; key discovery stopped working`,
    );
  }
  return [...words].sort();
}

function walk(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return walk(path);
    return path.endsWith(".ts") ? [path] : [];
  });
}

/** The keys the validator reads of `base`, through a proxy. */
function traced(context: Context, base: Value): string[] {
  const seen = new Set<string>();
  const note = (key: string | symbol) => {
    if (typeof key === "string") seen.add(key);
  };
  const proxy = new Proxy(
    { ...base },
    {
      get: (target, key, receiver) => {
        note(key);
        return Reflect.get(target, key, receiver);
      },
      has: (target, key) => {
        note(key);
        return Reflect.has(target, key);
      },
      getOwnPropertyDescriptor: (target, key) => {
        note(key);
        return Reflect.getOwnPropertyDescriptor(target, key);
      },
    },
  );
  context.check(proxy);
  return [...seen];
}

/**
 * The keys `context` accepts among `candidates` and the keys its validator
 * reads. Throws, naming the file to fix, whenever the answer cannot be trusted.
 */
export function acceptedKeys(context: Context, candidates: readonly string[]): Set<string> {
  if (context.keys !== undefined) {
    if (context.keys.length === 0) throw new Error(`${context.id}: the loader's shape has no keys`);
    return new Set(context.keys);
  }
  if (context.bases.length === 0) throw new Error(`${context.id}: no base value in ${BASES}`);
  const unknownFor = context.bases.map((base) => {
    const problem = context.check(base);
    if (problem !== null)
      throw new Error(
        `${context.id}: base ${JSON.stringify(base)} in ${BASES} is not valid: ${problem}`,
      );
    const unknown = context.check({ ...base, [SENTINEL]: undefined });
    if (unknown === null)
      throw new Error(`${context.id}: the validator accepts any key, so its keys cannot be listed`);
    return unknown;
  });
  const keys = new Set([
    ...candidates,
    ...context.bases.flatMap((base) => [...Object.keys(base), ...traced(context, base)]),
  ]);
  const accepted = new Set<string>();
  for (const key of keys) {
    const takes = context.bases.some(
      (base) =>
        Object.hasOwn(base, key) ||
        [undefined, ...samplesOf(key)].some(
          (value) => context.check({ ...base, [key]: value }) === null,
        ),
    );
    const known = context.bases.some(
      (base, i) =>
        context.check({ ...base, [key]: undefined }) !== unknownFor[i]?.replaceAll(SENTINEL, key),
    );
    const refused = context.refused?.includes(key) === true;
    if (takes && refused)
      throw new Error(`${context.id}: "${key}" is accepted now; drop it from refused in ${BASES}`);
    if (takes) accepted.add(key);
    else if (known && !refused) {
      throw new Error(
        `${context.id}: the validator knows "${key}" but takes no probe value; add one to PROBE_SAMPLES in ${HERE}, or list it as refused`,
      );
    }
  }
  for (const key of context.refused ?? []) {
    if (!keys.has(key))
      throw new Error(
        `${context.id}: refused key "${key}" is no longer known; drop it in ${BASES}`,
      );
  }
  return accepted;
}

export interface SettingEntry {
  readonly name: string;
  readonly description: string;
  readonly default: string;
}

export interface PoolsDrift {
  /** Accepted by a loader, not in the reference: the name to add and where it is accepted. */
  readonly missing: readonly { readonly name: string; readonly by: string }[];
  /** In the reference, accepted by no loader in its scope. */
  readonly stale: readonly string[];
  /** Fixed defaults the loaders do not fill, and `required` claims they do not make. */
  readonly defaults: readonly string[];
}

/** The scope a reference name belongs to, and its key; `null`: none. */
function resolve(name: string, scopes: readonly Scope[]): { scope: Scope; key: string } | null {
  for (const scope of scopes) {
    const key = name.startsWith(scope.prefix) ? name.slice(scope.prefix.length) : "";
    if (key !== "" && !key.includes(".")) return { scope, key };
  }
  return null;
}

function parsedDefault(text: string): { value: unknown } | null {
  try {
    return { value: JSON.parse(text) };
  } catch {
    return null;
  }
}

const shown = (value: unknown) => (value === undefined ? "nothing" : JSON.stringify(value));

/** The reference against the loaders: missing and stale names, and defaults. */
export function comparePools(
  entries: readonly SettingEntry[],
  scopes: readonly Scope[],
  candidates: readonly string[],
): PoolsDrift {
  const accepted = new Map<Context, Set<string>>();
  for (const context of new Set(scopes.flatMap((scope) => scope.contexts))) {
    accepted.set(context, acceptedKeys(context, candidates));
  }
  const names = new Set(entries.map((entry) => entry.name));
  const missing: { name: string; by: string }[] = DYNAMIC.filter((name) => !names.has(name)).map(
    (name) => ({
      name,
      by: "a dynamic map key",
    }),
  );
  for (const [context, keys] of accepted) {
    const prefixes = [
      ...scopes.filter((scope) => scope.contexts.includes(context)).map((scope) => scope.prefix),
      ...(context.coveredBy ?? []),
    ];
    for (const key of keys) {
      const name = `${prefixes[0]}${key}`;
      if (
        !prefixes.some((prefix) => names.has(prefix + key)) &&
        !missing.some((m) => m.name === name)
      ) {
        missing.push({ name, by: context.id });
      }
    }
  }
  const stale: string[] = [];
  const defaults: string[] = [];
  for (const entry of entries) {
    if ((DYNAMIC as readonly string[]).includes(entry.name)) continue;
    const found = resolve(entry.name, scopes);
    const takers =
      found?.scope.contexts.filter((context) => accepted.get(context)?.has(found.key)) ?? [];
    const every = found?.scope.every === true;
    if (
      found === null ||
      takers.length === 0 ||
      (every && takers.length < found.scope.contexts.length)
    ) {
      stale.push(entry.name);
      continue;
    }
    defaults.push(...defaultProblems(entry, found.key, takers));
  }
  return { missing, stale, defaults };
}

/** A fixed default each loader fills when the key is absent; `required`: each base without it fails. */
function defaultProblems(entry: SettingEntry, key: string, takers: readonly Context[]): string[] {
  if (entry.default === "required") {
    const optional = takers.filter((context) => {
      const holding = context.bases.filter((base) => Object.hasOwn(base, key));
      return (
        holding.length === 0 ||
        holding.some((base) => context.check(withoutKey(base, key)) === null)
      );
    });
    return optional.length === 0
      ? []
      : [
          `\`${entry.name}\` says required, but ${optional.map((c) => c.id).join(", ")} loads without it`,
        ];
  }
  const fixed = parsedDefault(entry.default);
  if (fixed === null) return [];
  const seen: unknown[] = [];
  for (const context of takers) {
    for (const base of context.bases) {
      if (Object.hasOwn(base, key)) continue;
      for (const value of context.observe?.(base) ?? []) seen.push(value[key]);
    }
  }
  if (seen.length === 0) {
    return [
      `\`${entry.name}\` has the fixed default ${entry.default}, but no loaded value shows one; write it in words`,
    ];
  }
  const other = seen.filter((value) => !isDeepStrictEqual(value, fixed.value));
  if (other.length === 0) return [];
  const values = [...new Set(other.map(shown))].join(", ");
  return [`\`${entry.name}\` has the default ${entry.default}, but the loader fills ${values}`];
}

function withoutKey(base: Value, key: string): Value {
  const { [key]: _gone, ...rest } = base;
  return rest;
}

/** The drift as lines naming the file to edit; empty when there is none. */
export function describePoolsDrift(drift: PoolsDrift): string[] {
  return [
    ...drift.missing.map(
      ({ name, by }) =>
        `${POOLS_REFERENCE} is missing \`${name}\` (accepted by: ${by}); add an entry`,
    ),
    ...drift.stale.map(
      (name) =>
        `${POOLS_REFERENCE} names \`${name}\`, which no pools.json loader accepts there; remove or rename it`,
    ),
    ...drift.defaults.map((line) => `${POOLS_REFERENCE}: ${line}`),
  ];
}
