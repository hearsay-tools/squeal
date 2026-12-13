/**
 * Row 005-169: the scopes of the user's `pools.json` (`pools-inventory.ts`
 * says what a scope is). Every context's validator is the loader's own:
 * `poolsLeaf`, `stacksOf`, `laneOf` and each built-in provider's `validate`.
 * The bases are the only values written here; a provider kind without one
 * fails the inventory.
 */
import { poolsLeaf, type RemotePool, stacksOf } from "../../src/core/runner-host/remote/pools.js";
import { agent37Settings } from "../../src/core/runner-host/remote/providers/agent37/config.js";
import { PROVIDER_KINDS, providerOf } from "../../src/core/runner-host/remote/providers/index.js";
import { proxmoxSettings } from "../../src/core/runner-host/remote/providers/proxmox/config.js";
import { LANE_DEFAULTS, laneOf } from "../../src/core/runner-host/remote/settings.js";
import { type Context, POOLS_REFERENCE, type Scope, type Value } from "./pools-inventory.js";

const HERE = "test/docs/pools-scopes.ts";

const PROXMOX_BASE: Value = {
  apiUrl: "https://pve.example:8006",
  pveNode: "pve",
  template: 100,
  pool: "squeal",
};

/** A valid `providerConfig` per built-in provider kind; a new kind fails until it has one. */
const PROVIDER_BASES: Readonly<Record<string, readonly Value[]>> = {
  ssh: [{ target: "build-box" }],
  command: [{ acquire: ["lan-up"] }],
  agent37: [{}],
  proxmox: [PROXMOX_BASE, { ...PROXMOX_BASE, guestType: "lxc" }],
};

function providerBases(kind: string): readonly Value[] {
  const bases = PROVIDER_BASES[kind];
  if (bases === undefined) {
    throw new Error(
      `provider "${kind}" has no base config in ${HERE}: add one, then document its providerConfig in ${POOLS_REFERENCE}`,
    );
  }
  return bases;
}

/** A pool or legacy entry of `kind`: `ssh` through its top-level `target`. */
function entryOf(kind: string): Value {
  const [config] = providerBases(kind);
  return kind === "ssh" ? { ...config } : { provider: kind, providerConfig: config };
}

const first = (made: { problem: string } | object): string | null =>
  "problem" in made ? (made as { problem: string }).problem : null;

function poolProblem(entry: Value): string | null {
  const made = poolsLeaf({ p: entry });
  return typeof made === "string" ? made : (made.problems[0] ?? null);
}

function keptPool(entry: Value): RemotePool | undefined {
  const made = poolsLeaf({ p: entry });
  return typeof made === "string"
    ? undefined
    : (made.kept as { pools: Record<string, RemotePool> }).pools.p;
}

const LOCAL: RemotePool = { name: "local", provider: "local" };

/** The pool as each stack that names it fills it: alone, and beside a `local` pool. */
function inStacks(entry: Value): Value[] {
  const pool = keptPool(entry);
  if (pool === undefined) return [];
  return [["p"], ["local", "p"]].flatMap((stack) => {
    const made = stacksOf({ k: { stack } }, { p: pool, local: LOCAL }, []);
    const filled = made.stacks.k?.pools.find((each) => each.name === "p");
    return filled === undefined ? [] : [filled as unknown as Value];
  });
}

function laneValue(entry: Value): Value {
  const made = laneOf(entry);
  if ("problem" in made) throw new Error(`${HERE}: ${JSON.stringify(entry)} ${made.problem}`);
  return made.lane as unknown as Value;
}

function providerContext(kind: string): Context {
  const provider = providerOf(kind);
  if (provider === null) throw new Error(`no provider "${kind}"`);
  const settings =
    kind === "agent37"
      ? agent37Settings
      : kind === "proxmox"
        ? (c: Value) => proxmoxSettings(c, "~")
        : null;
  return {
    id: `${kind} providerConfig`,
    bases: providerBases(kind),
    // As `machineOf` merges it: the entry's `node` and `cache` under `providerConfig`.
    check: (config) =>
      provider.validate({ node: LANE_DEFAULTS.node, cache: LANE_DEFAULTS.cache, ...config }),
    observe: (config) => {
      const merged = laneValue({ provider: kind, providerConfig: config }).providerConfig as Value;
      return [{ ...merged, ...(settings === null ? {} : settings(merged)) }];
    },
  };
}

/** Every scope of `pools.json`, built from the loader's top-level keys and the provider registry. */
export function poolsScopes(
  topKeys: readonly string[],
  observeTop: () => Value,
  kinds: readonly string[] = PROVIDER_KINDS,
): Scope[] {
  const top: Context = {
    id: "top level",
    bases: [{}],
    check: () => null,
    keys: topKeys,
    observe: () => [observeTop()],
  };
  const local: Context = {
    id: "local pool",
    bases: [{ provider: "local" }],
    check: poolProblem,
    observe: (entry) => [keptPool(entry) as unknown as Value],
  };
  const lanePools = kinds.map(
    (kind): Context => ({
      id: `${kind} pool`,
      bases:
        kind === "ssh" ? [entryOf(kind), { ...entryOf(kind), lanes: ["edit"] }] : [entryOf(kind)],
      check: poolProblem,
      refused: ["start", "listWhenDormant"],
      observe: inStacks,
    }),
  );
  const diskCheck: Context = {
    id: "diskCheck",
    bases: [{}],
    check: (value) => first(laneOf({ ...entryOf("ssh"), diskCheck: value })),
    observe: (value) =>
      kinds.map((kind) => laneValue({ ...entryOf(kind), diskCheck: value }).diskCheck as Value),
  };
  const providers = kinds.map(providerContext);
  const proxmox = kinds.includes("proxmox") ? providerOf("proxmox") : null;
  const tls: Context | null =
    proxmox === null
      ? null
      : {
          id: "proxmox tls",
          bases: [{ caFile: "ca.pem" }, { fingerprint: "ab".repeat(32) }, { insecure: true }],
          check: (value) =>
            proxmox.validate({
              node: "node",
              cache: ".squeal-remote",
              ...PROXMOX_BASE,
              tls: value,
            }),
        };
  const sshPool = keptPool(entryOf("ssh"));
  if (sshPool === undefined) throw new Error(`${HERE}: the ssh base pool is not valid`);
  const pools = { p: sshPool, local: LOCAL };
  const stacked: Context = {
    id: "stacked repository entry",
    bases: [{ stack: ["p"] }, { stack: ["local", "p"] }],
    check: (entry) => stacksOf({ k: entry }, pools, []).problems[0] ?? null,
    observe: (entry) => {
      const made = stacksOf({ k: entry }, pools, []).stacks.k;
      return made === undefined ? [] : [made as unknown as Value];
    },
  };
  const legacy: Context = {
    id: "legacy repository entry",
    bases: [entryOf("ssh")],
    check: (entry) => first(laneOf(entry)),
    observe: (entry) => [laneValue(entry)],
    coveredBy: ["pools.<name>."],
  };
  return [
    { prefix: "", contexts: [top] },
    { prefix: "pools.<name>.", contexts: [local, ...lanePools] },
    { prefix: "pools.<name>.diskCheck.", contexts: [diskCheck] },
    ...kinds.map((kind, i) => ({
      prefix: `pools.<${kind}-pool>.providerConfig.`,
      contexts: [providers[i] as Context],
    })),
    { prefix: "pools.<name>.providerConfig.", contexts: providers, every: true },
    ...(tls === null
      ? []
      : [{ prefix: "pools.<proxmox-pool>.providerConfig.tls.", contexts: [tls] }]),
    { prefix: "repositories.<key>.", contexts: [stacked, legacy] },
  ];
}
