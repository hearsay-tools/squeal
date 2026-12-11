import { isRecord } from "../fs/json.js";
import { type NamedPart, partsRefusal, type Refusal } from "./export-check.js";
import { SELECT_FORMAT, type SelectPlan } from "./select-types.js";

/*
 * Spec 018 D40 item 1 (row 018-93): what `ci export --select <manifest>`
 * reads of the plan `ci select` wrote. The manifest bounds the export: the
 * parts must be its shards, and only the files it kept may be carried.
 */

/**
 * TODO(018-92): replace with `readSelectManifest` from `select-read.ts`
 * (row 018-92 owns the shared reader). A minimal stand-in with its
 * signature: the plan, or why the text is none.
 */
export function readSelectManifest(text: string): SelectPlan | string {
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch (error) {
    return `not JSON (${(error as Error).message})`;
  }
  if (!isRecord(value) || value.format !== SELECT_FORMAT) return `not a ${SELECT_FORMAT} plan`;
  const projects = value.projects;
  const projectsOk =
    Array.isArray(projects) &&
    projects.every(
      (p) =>
        isRecord(p) &&
        typeof p.project === "string" &&
        typeof p.full === "boolean" &&
        Array.isArray(p.selected) &&
        p.selected.every((f) => isRecord(f) && typeof f.path === "string") &&
        Array.isArray(p.kept) &&
        p.kept.every((k) => typeof k === "string"),
    );
  const ok =
    typeof value.full === "boolean" &&
    projectsOk &&
    Array.isArray(value.shards) &&
    value.shards.every((s) => isRecord(s) && Array.isArray(s.files));
  return ok ? (value as unknown as SelectPlan) : `a malformed ${SELECT_FORMAT} plan`;
}

/**
 * TODO(018-92): `partsRefusal(parts, head, { selected })` once row 018-92
 * lands; it refuses parts that dropped proven-kept specs unless `selected`.
 * Until then the option has nothing to relax.
 */
export function selectedPartsRefusal(
  parts: readonly NamedPart[],
  head: string | null,
  _options: { readonly selected: boolean },
): Refusal | null {
  return partsRefusal(parts, head);
}

/**
 * D40: the plan selected nothing to run, so `ci export --carry --select`
 * takes no part and carries the earlier pushes' files alone.
 */
export function selectsNothing(plan: SelectPlan): boolean {
  return !plan.full && plan.shards.length === 0;
}

/**
 * D40 "Selected-shard completeness": parts of a selected run are the plan's
 * shards, `1/N` to `N/N` with `N` the plan's shard count, an empty shard's
 * part too; `null` when every part says so. That each index has one part
 * is `partsRefusal`'s rule.
 */
export function planShardRefusal(parts: readonly NamedPart[], plan: SelectPlan): Refusal | null {
  const count = plan.shards.length;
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
