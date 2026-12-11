import { ownMap } from "../core/ci/own-map.js";
import type { ShardPick } from "../core/ci/select-format.js";
import { DEFAULT_MAX_SHARDS, type ShardRequest } from "../core/ci/shards.js";

/*
 * Spec 018 D37, D38 (row 018-91): `squeal ci select`'s arguments. Every
 * error here is a usage error (exit 2); errors only the plan shows are the
 * command's (`refusal` in `ci-select.ts`).
 */

export type Format = "json" | "list" | "args";

export interface SelectArgs {
  readonly base: string | null;
  readonly to: string;
  readonly exports: readonly string[];
  readonly runner: string | null;
  readonly projects: readonly string[];
  readonly target: { node: string | null; platform: string | null; arch: string | null };
  readonly matchRunnerEnv: boolean;
  readonly format: Format;
  readonly z: boolean;
  readonly relativeToCwd: boolean;
  readonly out: string | null;
  readonly shards: ShardRequest;
  readonly pick: ShardPick | null;
  readonly githubOutput: boolean;
}

const VALUED = [
  "--base",
  "--to",
  "--export",
  "--runner",
  "--project",
  "--target-node",
  "--target-platform",
  "--target-arch",
  "--format",
  "--out",
  "--shards",
  "--target-seconds",
  "--max-shards",
  "--shard",
] as const;
type Valued = (typeof VALUED)[number];
const ONCE: readonly Valued[] = VALUED.filter((v) => v !== "--export" && v !== "--project");

const positive = (text: string | undefined): number | null => {
  if (text === undefined || !/^\d+$/.test(text)) return null;
  const n = Number(text);
  return n >= 1 ? n : null;
};

type Flags = { matchRunnerEnv: boolean; z: boolean; relativeToCwd: boolean; githubOutput: boolean };
type Collected = { readonly values: Record<Valued, string[]>; readonly flags: Flags };

/** The arguments by option, each value as given; or the first usage error. */
function collect(args: readonly string[]): Collected | { readonly error: string } {
  const values = ownMap(VALUED.map((v) => [v, [] as string[]] as const));
  const flags: Flags = {
    matchRunnerEnv: false,
    z: false,
    relativeToCwd: false,
    githubOutput: false,
  };
  for (let i = 0; i < args.length; i++) {
    const arg = args[i] as string;
    const name = VALUED.find((option) => arg === option || arg.startsWith(`${option}=`));
    if (name !== undefined) {
      const value = arg === name ? args[++i] : arg.slice(name.length + 1);
      if (value === undefined || value === "" || value.startsWith("--")) {
        return { error: `${name} takes a value` };
      }
      values[name].push(value);
    } else if (arg === "--match-runner-env") flags.matchRunnerEnv = true;
    else if (arg === "-z") flags.z = true;
    else if (arg === "--relative-to-cwd") flags.relativeToCwd = true;
    else if (arg === "--github-output") flags.githubOutput = true;
    else return { error: `unknown argument "${arg}"` };
  }
  for (const name of ONCE)
    if (values[name].length > 1) return { error: `${name} is given more than once` };
  return { values, flags };
}

/** The format and its flags, or why they do not go together. */
function formatOf(collected: Collected): Format | { readonly error: string } {
  const { values, flags } = collected;
  const format = values["--format"][0] ?? "json";
  if (format !== "json" && format !== "list" && format !== "args") {
    return { error: `--format ${format}: use json, list or args` };
  }
  if (flags.z && format === "json") return { error: "-z needs --format list or args" };
  if (flags.relativeToCwd && format !== "list")
    return { error: "--relative-to-cwd needs --format list" };
  if (format === "args" && values["--runner"][0] === "vitest") {
    return {
      error:
        "--format args refuses vitest: run the manifest with squeal ci record --select <manifest>",
    };
  }
  return format;
}

/** `squeal ci select`'s arguments, or the first usage error. */
export function parseSelect(args: readonly string[]): SelectArgs | { readonly error: string } {
  const collected = collect(args);
  if ("error" in collected) return collected;
  const { values, flags } = collected;
  const format = formatOf(collected);
  if (typeof format !== "string") return format;
  const one = (name: Valued) => values[name][0] ?? null;
  const shards = shardRequest(one("--shards"), one("--target-seconds"), one("--max-shards"));
  if ("error" in shards) return shards;
  const pick = shardPick(one("--shard"), shards);
  if (pick !== null && "error" in pick) return pick;
  return {
    base: one("--base"),
    to: one("--to") ?? "HEAD",
    exports: values["--export"],
    runner: one("--runner"),
    projects: values["--project"],
    target: {
      node: one("--target-node"),
      platform: one("--target-platform"),
      arch: one("--target-arch"),
    },
    format,
    out: one("--out"),
    shards:
      pick !== null && shards.kind === "none" ? { kind: "fixed", shards: pick.count } : shards,
    pick,
    ...flags,
  };
}

function shardRequest(
  shards: string | null,
  target: string | null,
  max: string | null,
): ShardRequest | { readonly error: string } {
  if (shards !== null && target !== null)
    return { error: "--shards and --target-seconds exclude each other" };
  if (max !== null && target === null) return { error: "--max-shards needs --target-seconds" };
  if (shards !== null) {
    const n = positive(shards);
    return n === null
      ? { error: "--shards takes a whole number from 1" }
      : { kind: "fixed", shards: n };
  }
  if (target === null) return { kind: "none" };
  const seconds = Number(target);
  if (!/^\d+(?:\.\d+)?$/.test(target) || !(seconds > 0)) {
    return { error: "--target-seconds takes a number above 0" };
  }
  const maxShards = max === null ? DEFAULT_MAX_SHARDS : positive(max);
  if (maxShards === null) return { error: "--max-shards takes a whole number from 1" };
  return { kind: "dynamic", targetSeconds: seconds, maxShards };
}

function shardPick(
  text: string | null,
  shards: ShardRequest,
): ShardPick | { readonly error: string } | null {
  if (text === null) return null;
  const [i, n] = text.split("/");
  const index = positive(i);
  const count = positive(n);
  if (index === null || count === null || index > count || text.split("/").length !== 2) {
    return { error: `--shard ${text}: write <i>/<n> with 1 <= i <= n` };
  }
  if (shards.kind === "fixed" && shards.shards !== count) {
    return { error: `--shard ${text} disagrees with --shards ${shards.shards}` };
  }
  return { index, count };
}
