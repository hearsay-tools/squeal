import { appendFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { planSelection, type TargetEnv } from "../core/ci/select.js";
import {
  argsView,
  githubOutput,
  listView,
  onlyShard,
  pickedFiles,
  type ShardPick,
} from "../core/ci/select-format.js";
import { readForSelect } from "../core/ci/select-git.js";
import { SELECT_FORMAT, type SelectPlan } from "../core/ci/select-types.js";
import {
  DEFAULT_MAX_SHARDS,
  packShards,
  type ShardRequest,
  shardCount,
} from "../core/ci/shards.js";
import { findWorktreeRoot } from "../core/fs/git-layout.js";
import type { CliIo } from "./main.js";

export const SELECT_USAGE =
  "usage: squeal ci select [--base <ref>] [--to <commit>] [--export <file|ref>]... [--runner <name>] [--project <name>]... [--target-node <ver>] [--target-platform <os>] [--target-arch <arch>] [--match-runner-env] [--format json|list|args] [-z] [--relative-to-cwd] [--out <file>] [--shards <n> | --target-seconds <s> [--max-shards <n>]] [--shard <i>/<n>] [--github-output]\n";

type Format = "json" | "list" | "args";

interface SelectArgs {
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

/** A Node pin file's version, or `null` when it names none Squeal can compare (`lts/*`). */
const PIN = /^v?\d+(?:\.\d+){0,2}$/;

/**
 * `squeal ci select` (spec 018 D37, D38): which test files `--to` must run,
 * per project, from exports of earlier commits, read with git alone; no
 * daemon, store or `node_modules`. Exit 0 on any plan, a full one included;
 * 2 on a usage error.
 */
export async function ciSelectCommand(args: readonly string[], io: CliIo): Promise<number> {
  const parsed = parseSelect(args);
  if ("error" in parsed) {
    io.stderr(`squeal ci select: ${parsed.error}\n${SELECT_USAGE}`);
    return 2;
  }
  const say = (text: string) => io.stderr(`squeal ci select: ${text}\n`);
  const cwd = io.cwd ?? process.cwd();
  const env = io.env ?? process.env;
  let plan: SelectPlan;
  try {
    plan = await planFor(parsed, cwd, env, say);
  } catch (error) {
    say(`could not plan (${error instanceof Error ? error.message : error}); running everything`);
    plan = fullPlan(parsed.shards, `error: ${error instanceof Error ? error.message : error}`);
  }
  const refused = refusal(parsed, plan);
  if (refused !== null) {
    io.stderr(`squeal ci select: ${refused}\n${SELECT_USAGE}`);
    return 2;
  }
  const text = render(parsed, plan);
  if (typeof text !== "string") {
    io.stderr(`squeal ci select: ${text.error}\n${SELECT_USAGE}`);
    return 2;
  }
  if (plan.full && parsed.format !== "json") {
    say(`the plan is full (${plan.reasons.join("; ")}): run the runner's full command`);
  }
  if (parsed.githubOutput) writeOutputs(plan, env, say);
  if (parsed.out === null) io.stdout(text);
  else writeFileSync(resolve(cwd, parsed.out), text);
  const selected = plan.projects.reduce((n, p) => n + p.selected.length, 0);
  const kept = plan.projects.reduce((n, p) => n + p.keptCount, 0);
  say(`${selected} selected, ${kept} kept, ${plan.shards.length} shard(s)`);
  return 0;
}

async function planFor(
  args: SelectArgs,
  cwd: string,
  env: Readonly<Record<string, string | undefined>>,
  say: (text: string) => void,
): Promise<SelectPlan> {
  const root = findWorktreeRoot(cwd);
  if (root === null) {
    say(`${cwd} is not inside a git worktree; running everything`);
    return fullPlan(args.shards, "no-commit: not a git worktree");
  }
  const read = await readForSelect({
    root,
    cwd,
    base: args.base,
    to: args.to,
    exports: args.exports,
    env,
  });
  for (const warning of read.warnings) say(warning);
  const pin = read.nodePin !== null && PIN.test(read.nodePin) ? read.nodePin : null;
  if (read.nodePin !== null && pin === null)
    say(`Node pin "${read.nodePin}" names no version to check`);
  const runner = args.matchRunnerEnv;
  const target: TargetEnv = {
    node: args.target.node ?? (runner ? process.version : pin),
    platform: args.target.platform ?? (runner ? process.platform : null),
    arch: args.target.arch ?? (runner ? process.arch : null),
  };
  return planSelection({
    to: read.to,
    exports: read.exports,
    fallback: read.fallback,
    target,
    runner: args.runner,
    projects: args.projects,
    shards: args.shards,
  });
}

/** D42's shape of a plan Squeal could not make: full, with a nonzero shard count. */
function fullPlan(shards: ShardRequest, reason: string): SelectPlan {
  return {
    format: SELECT_FORMAT,
    to: { commit: null },
    exports: [],
    full: true,
    reasons: [reason],
    projects: [],
    shards: packShards([], shardCount(shards, true, 0, 0)),
  };
}

/** D38: a usage error only the plan shows: two runners sharded, or a shard count it does not have. */
function refusal(args: SelectArgs, plan: SelectPlan): string | null {
  const runners = [...new Set(plan.projects.map((p) => p.runner))].sort();
  const sharded = args.shards.kind !== "none" || args.pick !== null || args.githubOutput;
  if (runners.length > 1 && (sharded || args.format === "args")) {
    return `the plan holds runners ${runners.join(", ")}; name one with --runner or --project`;
  }
  if (args.relativeToCwd && plan.projects.length !== 1) {
    return `--relative-to-cwd needs one project; the plan holds ${plan.projects.length}`;
  }
  if (args.pick !== null && plan.shards.length !== args.pick.count) {
    return `--shard ${args.pick.index}/${args.pick.count} names ${args.pick.count} shards; the plan has ${plan.shards.length}`;
  }
  return null;
}

function render(args: SelectArgs, plan: SelectPlan): string | { readonly error: string } {
  if (args.format === "json") return `${JSON.stringify(onlyShard(plan, args.pick), null, 2)}\n`;
  const files = pickedFiles(plan, args.pick);
  const cwdOf = (projects: typeof plan.projects) => {
    const cwds = [...new Set(projects.map((p) => p.cwd ?? ""))];
    return cwds.length === 1 ? (cwds[0] as string) : null;
  };
  if (args.format === "list") {
    return listView(files, args.z, args.relativeToCwd ? (cwdOf(plan.projects) ?? "") : null);
  }
  const runner = plan.projects[0]?.runner ?? args.runner;
  if (runner === undefined || runner === null) return "";
  const cwd = cwdOf(plan.projects);
  if (runner === "node-test" && cwd === null) {
    return {
      error: "--format args: the node-test projects have different cwds; name one with --project",
    };
  }
  return argsView(runner, files, cwd, args.z);
}

function writeOutputs(
  plan: SelectPlan,
  env: Readonly<Record<string, string | undefined>>,
  say: (text: string) => void,
): void {
  const file = env.GITHUB_OUTPUT;
  if (file === undefined || file === "") {
    say("--github-output: GITHUB_OUTPUT is not set; wrote no outputs");
    return;
  }
  try {
    appendFileSync(file, githubOutput(plan));
  } catch (error) {
    say(`--github-output: cannot append to ${file} (${(error as Error).message})`);
  }
}

const positive = (text: string | undefined): number | null => {
  if (text === undefined || !/^\d+$/.test(text)) return null;
  const n = Number(text);
  return n >= 1 ? n : null;
};

function parseSelect(args: readonly string[]): SelectArgs | { readonly error: string } {
  const values = Object.fromEntries(VALUED.map((v) => [v, [] as string[]])) as Record<
    Valued,
    string[]
  >;
  const flags = { matchRunnerEnv: false, z: false, relativeToCwd: false, githubOutput: false };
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
  const one = (name: Valued) => values[name][0] ?? null;
  const format = one("--format") ?? "json";
  if (format !== "json" && format !== "list" && format !== "args") {
    return { error: `--format ${format}: use json, list or args` };
  }
  if (flags.z && format === "json") return { error: "-z needs --format list or args" };
  if (flags.relativeToCwd && format !== "list")
    return { error: "--relative-to-cwd needs --format list" };
  if (format === "args" && one("--runner") === "vitest") {
    return {
      error:
        "--format args refuses vitest: run the manifest with squeal ci record --select <manifest>",
    };
  }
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
