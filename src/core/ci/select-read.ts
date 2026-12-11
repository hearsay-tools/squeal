import { isRecord } from "../fs/json.js";
import { SELECT_FORMAT, type SelectPlan } from "./select-types.js";

/*
 * Spec 018 D39 (row 018-92): the `squeal-select/1` manifest `squeal ci
 * select --out` wrote, read back by `squeal ci record --select` and by the
 * CI action's fallbacks (row 018-94). A manifest that does not read is a
 * refusal with its reason, never a throw: the caller runs everything
 * (D20.2). A reason a newer `ci select` adds is read as given, so a
 * planner one release ahead does not turn every shard into a full run.
 */

type Check = (value: unknown) => boolean;

const isString: Check = (value) => typeof value === "string";
const isCount: Check = (value) => Number.isSafeInteger(value) && (value as number) >= 0;
/** Milliseconds as `ci select` estimates them: from recorded durations, so fractional. */
const isMs: Check = (value) => typeof value === "number" && Number.isFinite(value) && value >= 0;
const isBoolean: Check = (value) => typeof value === "boolean";
const isArrayOf =
  (item: Check): Check =>
  (value) =>
    Array.isArray(value) && value.every(item);
const isStringOrNull: Check = (value) => value === null || isString(value);
const isNumberOrNull: Check = (value) => value === null || typeof value === "number";

/** A repository-relative path as a plan holds it: not empty, not absolute, no `..` segment. */
const isRelative: Check = (value) =>
  typeof value === "string" &&
  value !== "" &&
  !value.startsWith("/") &&
  !/^[A-Za-z]:/.test(value) &&
  !value.split(/[\\/]/).includes("..");

/** Whether `value` holds each named field, each passing its check; an absent optional passes. */
function has(
  value: unknown,
  fields: Readonly<Record<string, Check>>,
  optional: Readonly<Record<string, Check>> = {},
): boolean {
  if (!isRecord(value)) return false;
  for (const [name, check] of Object.entries(fields)) if (!check(value[name])) return false;
  for (const [name, check] of Object.entries(optional)) {
    if (value[name] !== undefined && !check(value[name])) return false;
  }
  return true;
}

const isSelected: Check = (value) =>
  has(value, { path: isRelative, reason: isString, estimatedMs: isMs });

const isProject: Check = (value) =>
  has(
    value,
    {
      project: isString,
      runner: isString,
      full: isBoolean,
      reasons: isArrayOf(isString),
      selected: isArrayOf(isSelected),
      kept: isArrayOf(isRelative),
      keptCount: isCount,
      unknownDurations: isCount,
    },
    { cwd: isString },
  );

const isExport: Check = (value) =>
  has(value, {
    commit: isStringOrNull,
    source: isString,
    squealVersion: isStringOrNull,
    keyFormat: isNumberOrNull,
    distance: isNumberOrNull,
  });

const isShardFile: Check = (value) => has(value, { project: isString, path: isRelative });

const isShard: Check = (value) =>
  has(value, {
    index: isCount,
    count: isCount,
    estimatedMs: isMs,
    files: isArrayOf(isShardFile),
  });

/** Why `shards` are not `1/n` to `n/n` in order, `n` their length; `null` when they are. */
function shardsRefusal(shards: readonly { index: number; count: number }[]): string | null {
  for (const [i, shard] of shards.entries()) {
    if (shard.count !== shards.length || shard.index !== i + 1) {
      return `shard ${i + 1} of ${shards.length} names itself ${shard.index}/${shard.count}`;
    }
  }
  return null;
}

/**
 * The plan `text` holds, or why it is none: not JSON, another format, or
 * not the shape of a `SelectPlan` (`select-types.ts`), its shards `1/n`
 * to `n/n` in order.
 */
export function readSelectManifest(text: string): SelectPlan | string {
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch (error) {
    return `the manifest is not JSON (${error instanceof Error ? error.message : String(error)})`;
  }
  if (!isRecord(value)) return "the manifest is not a JSON object";
  if (value.format !== SELECT_FORMAT) {
    return `the manifest's format is ${JSON.stringify(value.format)}, not ${SELECT_FORMAT}`;
  }
  const shaped = has(value, {
    to: (to) => has(to, { commit: isStringOrNull }),
    exports: isArrayOf(isExport),
    full: isBoolean,
    reasons: isArrayOf(isString),
    projects: isArrayOf(isProject),
    shards: isArrayOf(isShard),
  });
  if (!shaped) return `the manifest is not a ${SELECT_FORMAT} plan`;
  const plan = value as unknown as SelectPlan;
  const shards = shardsRefusal(plan.shards);
  return shards === null ? plan : `the manifest's shards do not read: ${shards}`;
}
