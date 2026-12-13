/**
 * Row 005-168 (spec 005 D6): every setting a config loader takes, nested
 * entries included, read from the loader's own leaves instead of a restated
 * list. 005-165's `leafPaths` gives the fixed keys of the loader's `Shape`;
 * a leaf that checks a list or a map of entries (`checks`, `nodeTest`,
 * `containers`, `capacity.projects`) is then called with recording proxies,
 * and every key it reads is a setting. Pure: nothing here reads a file or
 * runs a command. The detection limits are in `tasks/005-168/notes.md`.
 */

/** A leaf of a loader's `Shape` (`src/core/daemon/config-file.ts`). */
export type LeafRule = (value: unknown) => unknown;

/** Marks an object as a map from dynamic names to entries (`mapOf`). */
const MAP: unique symbol = Symbol("squeal settings map");

/** An object whose keys are names the user picks, not settings (`containers`, `capacity.projects`). */
export function mapOf(entries: Readonly<Record<string, unknown>>): Record<string, unknown> {
  const map = { ...entries };
  Object.defineProperty(map, MAP, { value: true, enumerable: false });
  return map;
}

export interface DiscoveryPlan {
  /** The loader's `Shape`. */
  readonly shape: object;
  /**
   * Values a structured leaf accepts, by its leaf path. A validator that stops
   * at the first missing required key reads the keys after it only with one.
   */
  readonly seeds: Readonly<Record<string, readonly unknown[]>>;
  /** The placeholder of each map's dynamic key, by the map's path: `containers` to `<name>`. */
  readonly placeholders: Readonly<Record<string, string>>;
  /**
   * Keys of an entry the validator looks up in a table of its own, which a
   * proxy cannot see, by the entry's path; the test takes them from a list
   * the compiler checks against the entry's type.
   */
  readonly typed: Readonly<Record<string, readonly string[]>>;
}

export interface Discovery {
  /** Every setting path: fixed keys, then nested entries' keys. */
  readonly names: readonly string[];
  /** Why the discovery cannot be trusted; empty when it can. */
  readonly problems: readonly string[];
  /** The leaf path each nested name was read under. */
  readonly topOf: ReadonlyMap<string, string>;
}

/** Keys a runtime reads on any object (serialisation, promises, coercion); never settings. */
const IGNORED = new Set(["toJSON", "then", "constructor", "toString", "valueOf"]);
/** The placeholder of a map nobody named; a key read below it is a problem. */
export const UNNAMED = "<?>";
/** The deepest path the discovery follows. */
const MAX_DEPTH = 8;
/** Values a typed key is tried with: one must be accepted. */
const GENERIC: readonly unknown[] = [true, false, 0, 1, 2, "x", [], ["x"], {}, null];

/** The shapes every discovered path is probed with: an entry, a list and a map of entries. */
const PROBES: readonly (() => unknown)[] = [
  () => ({}),
  () => [{}],
  () => mapOf({ probe: {} }),
  () => mapOf({ probe: [{}] }),
  () => mapOf({ "/probe": {} }),
  () => mapOf({ "/probe": [{}] }),
];

/** The dotted leaf paths of `shape` with their leaves, in the shape's order. */
export function shapeLeaves(shape: object, prefix = ""): [string, LeafRule][] {
  const leaves: [string, LeafRule][] = [];
  for (const [key, rule] of Object.entries(shape)) {
    if (typeof rule === "function") leaves.push([`${prefix}${key}`, rule as LeafRule]);
    else if (isPlain(rule)) leaves.push(...shapeLeaves(rule, `${prefix}${key}.`));
    else throw new Error(`shape entry "${prefix}${key}" is neither a leaf nor a shape`);
  }
  return leaves;
}

function isPlain(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/** Whether a leaf's answer keeps the whole value: `null`, or kept entries with no problem. */
export function accepted(result: unknown): boolean {
  if (result === null) return true;
  if (isPlain(result) && "kept" in result && Array.isArray(result.problems)) {
    return result.problems.length === 0;
  }
  return false;
}

/** One leaf call's record: the paths read, and the entries made. */
interface Run {
  readonly reads: Set<string>;
  readonly made: Set<string>;
  readonly overrides: ReadonlyMap<string, unknown>;
  readonly placeholders: Readonly<Record<string, string>>;
}

function wrap(value: unknown, path: string, run: Run): unknown {
  if (Array.isArray(value)) return value.map((entry) => wrap(entry, `${path}[]`, run));
  if (!isPlain(value)) return value;
  const isMap = (value as { [MAP]?: true })[MAP] === true;
  run.made.add(path);
  return new Proxy(
    { ...value },
    {
      get(target, key, receiver) {
        if (typeof key !== "string" || IGNORED.has(key)) return Reflect.get(target, key, receiver);
        const own = Object.hasOwn(target, key);
        const child =
          isMap && own ? `${path}.${run.placeholders[path] ?? UNNAMED}` : `${path}.${key}`;
        if (!(isMap && own)) run.reads.add(child);
        if (run.overrides.has(child)) return wrap(probeValue(run.overrides.get(child)), child, run);
        return own ? wrap(target[key], child, run) : undefined;
      },
    },
  );
}

function probeValue(value: unknown): unknown {
  return typeof value === "function" ? (value as () => unknown)() : value;
}

function depth(path: string): number {
  return path.split(/\.|\[\]/).length;
}

/** The path one segment up: `checks[].limits` for `checks[].limits.priority`, `checks` for `checks[]`. */
export function parentOf(path: string): string {
  if (path.endsWith("[]")) return path.slice(0, -2);
  const dot = path.lastIndexOf(".");
  return dot < 0 ? "" : path.slice(0, dot);
}

/** Reads every setting of `plan.shape`, nested entries included, and says when it cannot. */
export function discoverSettings(plan: DiscoveryPlan): Discovery {
  const leaves = shapeLeaves(plan.shape);
  const problems: string[] = [];
  const topOf = new Map<string, string>();
  /** The overrides that first reached each nested name, so its own probes reach it too. */
  const via = new Map<string, ReadonlyMap<string, unknown>>();
  const accepts = new Set<string>();
  const frontier: string[] = [];

  const call = (top: string, leaf: LeafRule, base: unknown, overrides: Map<string, unknown>) => {
    const run: Run = {
      reads: new Set(),
      made: new Set(),
      overrides,
      placeholders: plan.placeholders,
    };
    let result: unknown;
    try {
      result = leaf(wrap(base, top, run));
    } catch (error) {
      problems.push(`${top}: the leaf threw on a probe: ${(error as Error).message}`);
      return false;
    }
    const ok = accepted(result);
    if (ok) for (const path of run.made) accepts.add(path);
    for (const read of run.reads) {
      if (topOf.has(read)) continue;
      topOf.set(read, top);
      via.set(read, overrides);
      frontier.push(read);
    }
    return ok;
  };

  const bases = new Map<string, readonly (() => unknown)[]>();
  for (const [top, leaf] of leaves) {
    const seeds = (plan.seeds[top] ?? []).map((seed) => () => seed);
    bases.set(top, [...PROBES, ...seeds]);
    for (const probe of PROBES) call(top, leaf, probe(), new Map());
    for (const seed of plan.seeds[top] ?? []) {
      if (!call(top, leaf, seed, new Map())) {
        problems.push(`${top}: the seed ${JSON.stringify(seed)} is rejected; fix the seed`);
      }
    }
  }
  for (const top of Object.keys(plan.seeds)) {
    if (!leaves.some(([path]) => path === top)) problems.push(`${top}: seeded but not a leaf`);
  }

  const leafOf = new Map(leaves);
  while (frontier.length > 0) {
    const name = frontier.shift() as string;
    if (depth(name) > MAX_DEPTH) {
      problems.push(`${name}: deeper than ${MAX_DEPTH} segments; the discovery does not settle`);
      continue;
    }
    const top = topOf.get(name) as string;
    for (const base of bases.get(top) ?? []) {
      for (const probe of PROBES) {
        const overrides = new Map(via.get(name));
        overrides.set(name, probe);
        call(top, leafOf.get(top) as LeafRule, base(), overrides);
      }
    }
  }

  problems.push(...unsettled(topOf, accepts));
  problems.push(...addTyped(plan, leaves, topOf));
  const fixed = leaves.map(([path]) => path);
  const nested = [...topOf.keys()].filter((name) => !fixed.includes(name));
  return { names: [...fixed, ...nested], problems, topOf };
}

/** Names read under an unnamed map, or under an entry no probe or seed made acceptable. */
function unsettled(topOf: ReadonlyMap<string, string>, accepts: ReadonlySet<string>): string[] {
  const problems: string[] = [];
  for (const name of topOf.keys()) {
    if (name.includes(UNNAMED)) {
      problems.push(`${name}: a key read under a map with no placeholder; name it in the plan`);
    }
    const parent = parentOf(name);
    if (!accepts.has(parent)) {
      problems.push(
        `${name}: no probe or seed gave "${parent}" a value the loader accepts; add a seed`,
      );
    }
  }
  return problems;
}

/**
 * Adds `plan.typed`'s keys to `topOf`, each checked against the leaf: a seed
 * with the key set to some value is accepted, and one with an unknown key is
 * not, so the leaf tells keys apart.
 */
function addTyped(
  plan: DiscoveryPlan,
  leaves: readonly [string, LeafRule][],
  topOf: Map<string, string>,
): string[] {
  const problems: string[] = [];
  for (const [parent, keys] of Object.entries(plan.typed)) {
    const found = leaves.find(([path]) => parent.startsWith(path));
    if (found === undefined) {
      problems.push(`${parent}: typed but under no leaf`);
      continue;
    }
    const [top, leaf] = found;
    const takes = (key: string) =>
      (plan.seeds[top] ?? []).some((seed) =>
        GENERIC.some((value) => accepted(leaf(withKey(seed, top, parent, key, value)))),
      );
    if (takes("squealUnknownProbe")) {
      problems.push(`${parent}: the loader takes an unknown key, so typed keys prove nothing`);
    }
    for (const key of keys) {
      const name = `${parent}.${key}`;
      if (!takes(key)) problems.push(`${name}: typed, but the loader takes no value for it`);
      if (!topOf.has(name)) topOf.set(name, top);
    }
  }
  return problems;
}

/** The segments of a path below its leaf: `[]`, `<name>` or a key. */
export function segmentsBelow(path: string, top: string): string[] {
  const rest = path.slice(top.length);
  return rest.match(/\[\]|[^.[\]]+/g) ?? [];
}

/** The value at `segments` of plain JSON: a list's first entry, a map's first. */
export function valueAt(value: unknown, segments: readonly string[]): unknown {
  let at = value;
  for (const segment of segments) {
    if (segment === "[]") at = Array.isArray(at) ? at[0] : undefined;
    else if (segment.startsWith("<")) at = isPlain(at) ? Object.values(at)[0] : undefined;
    else at = isPlain(at) ? at[segment] : undefined;
  }
  return at;
}

/** A deep copy of plain JSON with `key` set (or removed, for `undefined`) on the entry at `parent`. */
export function withKey(
  seed: unknown,
  top: string,
  parent: string,
  key: string,
  value: unknown,
): unknown {
  const copy = structuredClone(seed);
  const entry = valueAt(copy, segmentsBelow(parent, top));
  if (!isPlain(entry)) return copy;
  if (value === undefined) delete entry[key];
  else entry[key] = value;
  return copy;
}
