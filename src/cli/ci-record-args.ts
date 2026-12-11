import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import type { PartShard } from "../core/ci/parts.js";
import type { ShardPick } from "../core/ci/select-format.js";
import { readSelectManifest } from "../core/ci/select-read.js";
import type { SelectPlan } from "../core/ci/select-types.js";
import { shardMismatch } from "../runners/vitest/ci-select.js";

/*
 * `squeal ci record`'s arguments (spec 018 D8), and D39's (row 018-92):
 * `--select <manifest>` with `--shard <i>/<n>` and `--project <name>`
 * (repeatable), all optional, so a `v0` CI file reads as before (D20.1).
 * Row 018-98: `--shard <i>/<n>` without `--select` filters nothing; it
 * labels the parts as shard `i` of `n` of a split the command made itself.
 */

export const RECORD_USAGE =
  "usage: squeal ci record [--out <dir>] [--shard <i>/<n>] [--select <manifest> [--project <name>]...] -- <command> [args...]\n";

export interface RecordArgs {
  readonly out: string | null;
  /** D39: the `ci select --out` manifest; `null` without `--select`. */
  readonly select: string | null;
  /** D39: the manifest's shard to run; row 018-98: without `select`, the parts' label only. */
  readonly shard: ShardPick | null;
  /** The manifest's projects the filter applies to; empty: all. */
  readonly projects: readonly string[];
  readonly command: readonly [string, ...string[]];
}

type Usage = { readonly error: string };

const VALUED = ["--out", "--select", "--shard", "--project"] as const;

/** The arguments, or the first usage error. */
export function parseRecord(args: readonly string[]): RecordArgs | Usage {
  const values: Record<(typeof VALUED)[number], string[]> = {
    "--out": [],
    "--select": [],
    "--shard": [],
    "--project": [],
  };
  for (let i = 0; i < args.length; i++) {
    const arg = args[i] as string;
    if (arg === "--") {
      const [program, ...rest] = args.slice(i + 1);
      if (program === undefined) return { error: "no command after --" };
      return withCommand(values, [program, ...rest]);
    }
    const name = VALUED.find((option) => arg === option || arg.startsWith(`${option}=`));
    if (name === undefined) return { error: `unknown argument "${arg}"` };
    const value = arg === name ? args[++i] : arg.slice(name.length + 1);
    if (value === undefined || value === "" || value.startsWith("--")) {
      return { error: `${name} names no ${noun(name)}` };
    }
    values[name].push(value);
  }
  return { error: "no command: put it after --" };
}

function noun(name: (typeof VALUED)[number]): string {
  if (name === "--out") return "directory";
  if (name === "--select") return "manifest";
  return name === "--shard" ? "shard" : "project";
}

function withCommand(
  values: Record<(typeof VALUED)[number], string[]>,
  command: readonly [string, ...string[]],
): RecordArgs | Usage {
  for (const name of ["--out", "--select", "--shard"] as const) {
    if (values[name].length > 1) return { error: `${name} is given more than once` };
  }
  const select = values["--select"][0] ?? null;
  const shardText = values["--shard"][0] ?? null;
  if (select === null && values["--project"].length > 0) {
    return { error: "--project filters a --select manifest: name it" };
  }
  const shard = shardText === null ? null : shardOf(shardText);
  if (shard !== null && "error" in shard) return shard;
  const out = values["--out"][0] ?? null;
  return { out, select, shard, projects: values["--project"], command };
}

function shardOf(text: string): ShardPick | Usage {
  const match = /^(\d+)\/(\d+)$/.exec(text);
  const index = Number(match?.[1]);
  const count = Number(match?.[2]);
  if (match === null || index < 1 || index > count) {
    return { error: `--shard ${text}: write <i>/<n> with 1 <= i <= n` };
  }
  return { index, count };
}

/**
 * D39: the plan `--select` names, read from `cwd`; `plan: null` with a
 * warning when it does not read (D20.2: every spec runs, split by hash
 * under `--shard`); a usage error when `--shard`'s count is not the plan's.
 */
export function manifestFor(
  args: RecordArgs,
  cwd: string,
): { readonly plan: SelectPlan | null; readonly warning?: string } | Usage {
  if (args.select === null) return { plan: null };
  let read: SelectPlan | string;
  try {
    read = readSelectManifest(readFileSync(resolve(cwd, args.select), "utf8"));
  } catch (error) {
    read = `it does not read (${error instanceof Error ? error.message : String(error)})`;
  }
  if (typeof read === "string") {
    const split =
      args.shard === null
        ? ""
        : `, split by hash for shard ${args.shard.index}/${args.shard.count}`;
    return { plan: null, warning: `--select ${args.select}: ${read}; every spec runs${split}` };
  }
  const mismatch = shardMismatch(read, args.shard);
  return mismatch === null ? { plan: read } : { error: mismatch };
}

/**
 * Row 018-98: the label `--shard` puts on the parts when no `--select`
 * filters the run, so the command chose the shard's files; `null` otherwise.
 */
export function shardLabel(args: RecordArgs): ShardPick | null {
  return args.select === null ? args.shard : null;
}

/**
 * Row 018-98: a process's part shard under `label`: `label`, `labelled`;
 * with a note when the runner ran a shard of its own that `label` is not
 * (the part then says `label`, as the job's place in the split). `null`
 * label: the runner's own shard, unchanged.
 */
export function labelShard(
  own: PartShard,
  label: ShardPick | null,
): { readonly shard: PartShard; readonly note?: string } {
  if (label === null) return { shard: own };
  const shard: PartShard = { index: label.index, count: label.count, labelled: true };
  const same = own.index === label.index && own.count === label.count;
  if (own.count === 1 || same) return { shard };
  const note = `the runner ran its own shard ${own.index}/${own.count}; the part says ${label.index}/${label.count}, as --shard names it`;
  return { shard, note };
}
