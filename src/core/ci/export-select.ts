import type { NamedPart, Refusal } from "./export-check.js";
import type { SelectPlan } from "./select-types.js";

/*
 * Spec 018 D40 item 1 (row 018-93): what `ci export --select <manifest>`
 * reads of the plan `ci select` wrote. The manifest bounds the export: the
 * parts must be its shards, and only the files it kept may be carried.
 */

/**
 * D40: the plan selected nothing to run, so `ci export --carry --select`
 * may take no part and carry the earlier pushes' files alone; parts it is
 * given are read all the same (review 0.1.789 B1).
 */
export function selectsNothing(plan: SelectPlan): boolean {
  return !plan.full && plan.shards.length === 0;
}

/**
 * D40 "Selected-shard completeness": parts of a selected run are the plan's
 * shards, `1/N` to `N/N` with `N` the plan's shard count, an empty shard's
 * part too; `null` when every part says so. That each index has one part
 * is `partsRefusal`'s rule. A plan of no shard takes any run's parts, which
 * are evidence all the same (review 0.1.789 B1).
 */
export function planShardRefusal(parts: readonly NamedPart[], plan: SelectPlan): Refusal | null {
  const count = plan.shards.length;
  // Review 0.1.789 B1: a plan of no shard planned no run; any run's parts are evidence, complete by `partsRefusal`.
  if (count === 0) return null;
  for (const { file, part } of parts) {
    if (part.header.runner === "node-test") continue;
    const { shard } = part.header;
    if (shard.count !== count) {
      const text = `${file} is shard ${shard.index}/${shard.count}, and the plan has ${count} shard${count === 1 ? "" : "s"}: export the parts of the run the plan planned`;
      return { kind: "shards", text };
    }
  }
  return null;
}

/** D40: the files a carry may take, by project: a non-full project's kept files. */
export function keptByProject(plan: SelectPlan): ReadonlyMap<string, ReadonlySet<string>> {
  return new Map(plan.projects.filter((p) => !p.full).map((p) => [p.project, new Set(p.kept)]));
}
