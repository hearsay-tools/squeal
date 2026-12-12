import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import type { CiExport } from "../core/ci/export.js";
import { carryForward } from "../core/ci/export-carry.js";
import { carryStateOf, headTree } from "../core/ci/export-carry-state.js";
import type { NamedPart } from "../core/ci/export-check.js";
import { keptByProject, planShardRefusal, selectsNothing } from "../core/ci/export-select.js";
import { readSelectManifest } from "../core/ci/select-read.js";
import type { SelectPlan } from "../core/ci/select-types.js";
import type { ExportHeader } from "../core/store/imports.js";
import { absolutePathIn, RESULTS_FORMAT } from "../core/store/transfer-bundle.js";
import type { AbsolutePath } from "../core/types/common.js";
import type { ExportArgs } from "./ci-export-args.js";

/*
 * Spec 018 D40 (row 018-93): `ci export`'s pull-request stage. `--select`
 * reads the plan the parts were run by and marks the export `carry`;
 * `--carry` adds the earlier pushes' verified passes; `--carry` and
 * `--with-input-hashes` attach `carryState`. A plan that selected nothing
 * takes no part.
 */

/** An export that refused nothing. */
export type Exported = Exclude<CiExport, { readonly refused: unknown }>;

/** The plan `--select` names, or why it does not read; `null` without `--select`. */
export function planOf(args: ExportArgs, cwd: string): SelectPlan | null | string {
  if (args.select === null) return null;
  const file = resolve(cwd, args.select);
  let text: string;
  try {
    text = readFileSync(file, "utf8");
  } catch (error) {
    return `cannot read --select ${file}: ${(error as Error).message}`;
  }
  const plan = readSelectManifest(text);
  return typeof plan === "string" ? `--select ${file}: ${plan}` : plan;
}

/** D40: whether the export takes no part: `--carry` beside a plan that selected nothing. */
export function takesNoPart(args: ExportArgs, plan: SelectPlan | null): boolean {
  return args.carry.length > 0 && plan !== null && selectsNothing(plan);
}

/** Why the parts are not the plan's shards, or `null`. */
export function planRefusal(parts: readonly NamedPart[], plan: SelectPlan | null): string | null {
  if (plan === null) return null;
  return planShardRefusal(parts, plan)?.text ?? null;
}

/** The export of no part: the header and nothing else, for `carryForward` to fill. */
export function emptyExport(header: ExportHeader): Exported {
  const zero = {
    testFiles: 0,
    results: 0,
    failed: 0,
    unkeyed: 0,
    uncertified: 0,
    withheld: 0,
    ambiguous: 0,
    inspector: 0,
    unwatched: 0,
    absolute: 0,
    nodeTestLeftOut: 0,
    endpoints: 0,
  };
  return {
    bundle: {
      format: RESULTS_FORMAT,
      header,
      environments: [],
      testFiles: [],
      observedStartup: [],
      results: [],
    },
    counts: zero,
    uncertified: [],
    withheld: [],
    absolute: [],
    nodeTestLines: [],
    job: { environments: [], observedStartup: [] },
  };
}

/** Whether `args` ask for the pull-request stage at all. */
export function carries(args: ExportArgs): boolean {
  return args.carry.length > 0 || args.select !== null || args.withInputHashes;
}

export interface Staged {
  readonly exported: Exported;
  /** Test files carried from `--carry`. */
  readonly carried: number;
  readonly lines: readonly string[];
}

/** `exported` after the D40 stage; a string when `carryState` cannot be read. */
export async function carryStage(
  exported: Exported,
  args: ExportArgs,
  context: {
    readonly root: AbsolutePath;
    readonly cwd: string;
    readonly parts: readonly NamedPart[];
    readonly plan: SelectPlan | null;
  },
): Promise<Staged | string> {
  const tree = await headTree(context.root);
  if (typeof tree === "string") return `cannot read HEAD's tree: ${tree}`;
  let bundle = exported.bundle;
  let carried = 0;
  const lines: string[] = [];
  if (args.carry.length > 0) {
    const result = await carryForward({
      root: context.root,
      cwd: context.cwd,
      tree,
      bundle,
      job: exported.job,
      ran: new Set(context.parts.flatMap(({ part }) => part.testFiles.map((f) => f.path))),
      kept: context.plan === null ? null : keptByProject(context.plan),
      carry: args.carry,
    });
    ({ bundle, carried } = result);
    lines.push(...result.lines);
  }
  if (args.carry.length > 0 || args.select !== null) {
    bundle = { ...bundle, header: { ...bundle.header, carry: true } };
  }
  // D2: a carried file was checked as its export was written; the whole is checked again here.
  const absolute = absolutePathIn(bundle);
  if (absolute !== null) return `the export would hold the absolute path ${absolute}`;
  if (args.carry.length > 0 || args.withInputHashes) {
    const state = carryStateOf(bundle, tree);
    if (typeof state === "string") return `cannot record carryState: ${state}`;
    bundle = { ...bundle, carryState: state };
  }
  const counts = {
    ...exported.counts,
    testFiles: bundle.testFiles.length,
    results: bundle.results.length,
  };
  return { exported: { ...exported, bundle, counts }, carried, lines };
}
