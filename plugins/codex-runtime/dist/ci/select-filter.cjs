// Spec 018 D39 (row 018-92): the in-process filter `squeal ci record
// --select <manifest> [--shard i/n]` puts on the project's own Vitest run.
// `ci record` reads the manifest and writes the slice this process needs to
// a private JSON file the variable `SQUEAL_CI_SELECT` names (never argv, never
// the paths in the environment, so no argument-length limit applies):
//
//   { root, shard: { index, count } | null,
//     drop: ["<project>\0<path>", ...],          proven kept: left out
//     assigned: [["<project>\0<path>", i], ...] } the manifest's shard of each file
//
// `vitest-ci.cjs` calls `applySelect` in its `Vitest.prototype.start` wrap,
// before the original `start`. It wraps the instance's
// `specifications.getRelevantTestSpecifications` (Vitest 4.1.10 and 5.0.3
// both list a run's specs through it, then throw `FilesNotFoundError` for
// none, which `passWithNoTests` on the main config turns into exit 0) and
// removes specs, never adds them:
//
// 1. a spec whose `(project.name, path)` is in `drop` is left out;
// 2. under a shard, a spec the manifest assigns runs in its shard only;
// 3. under a shard, any other spec (a new project, a file the plan never
//    listed, every spec of an export-less full plan) runs where
//    `hash(project "\0" path) % n + 1` names (its absolute id in place of
//    the path outside the root); so no spec is dropped by every shard.
//
// It refuses, and Vitest runs unmodified, when the run has positional file
// filters, its own `--shard`, `--changed` or `--related`: each already
// narrows the specs in a way the manifest does not know (D20.2). CommonJS
// with Node built-ins only; it never throws into the run.
"use strict";
const { parse } = JSON;
const fs = require("node:fs");
const path = require("node:path");
const { createHash } = require("node:crypto");

const SELECT_VARIABLE = "SQUEAL_CI_SELECT";

/** The slice `ci record` wrote, or `null` when none was named; a slice that does not read is an error. */
function readSlice(env = process.env) {
  const file = env[SELECT_VARIABLE];
  if (typeof file !== "string" || file === "") return null;
  const value = parse(fs.readFileSync(file, "utf8"));
  const shard = value.shard ?? null;
  if (shard !== null && !(shard.index >= 1 && shard.index <= shard.count)) {
    throw new Error(`the --select slice names shard ${shard.index}/${shard.count}`);
  }
  if (typeof value.root !== "string") throw new Error("the --select slice names no root");
  return {
    roots: roots(value.root),
    shard,
    drop: new Set(Array.isArray(value.drop) ? value.drop : []),
    assigned: new Map(Array.isArray(value.assigned) ? value.assigned : []),
  };
}

/** `root` and its real path: Vitest's module ids may name either. */
function roots(root) {
  try {
    const real = fs.realpathSync(root);
    return real === root ? [root] : [root, real];
  } catch {
    return [root];
  }
}

/** `moduleId` relative to the root, `/`-separated; `null` outside it. */
function relativeTo(roots, moduleId) {
  for (const root of roots) {
    const relative = path.relative(root, moduleId);
    if (relative !== "" && !relative.startsWith("..") && !path.isAbsolute(relative)) {
      return relative.split(path.sep).join("/");
    }
  }
  return null;
}

/** D39's `deterministicHash(project + "\0" + path) % n + 1`: the first four bytes of its SHA-256. */
function hashShard(key, count) {
  return (createHash("sha256").update(key).digest().readUInt32BE(0) % count) + 1;
}

/** Why `vitest`'s run already narrows its specs, or `null`. */
function narrowed(vitest, filters) {
  const config = vitest.config ?? {};
  if (Array.isArray(filters) && filters.length > 0) {
    return `the command names test files (${filters.join(" ")})`;
  }
  if (config.shard)
    return `Vitest runs its own --shard ${config.shard.index}/${config.shard.count}`;
  if (config.changed) return "Vitest runs with --changed";
  if (Array.isArray(config.related) && config.related.length > 0) {
    return "Vitest runs with --related";
  }
  return null;
}

/**
 * Puts `slice`'s filter on `vitest`'s spec list. Returns the run's selection,
 * `{ shard, kept }` (`kept`: the keys left out as proven kept), which the
 * part's header records; or a string, why the run stays unmodified.
 */
function applySelect(vitest, filters, slice) {
  const why = narrowed(vitest, filters);
  if (why !== null) return `${why}; --select is not applied, Vitest runs as the command says`;
  const specifications = vitest.specifications;
  const original = specifications?.getRelevantTestSpecifications;
  if (typeof original !== "function") {
    return "this Vitest lists no specs through specifications.getRelevantTestSpecifications; --select is not applied";
  }
  const selection = { shard: slice.shard, kept: new Set() };
  const keep = (spec) => {
    const name = String(spec?.project?.name ?? "");
    const id = typeof spec?.moduleId === "string" ? spec.moduleId : null;
    const relative = id === null ? null : relativeTo(slice.roots, id);
    // A spec outside the root is no manifest's: it is split by its own id.
    const key = `${name}\0${relative ?? id}`;
    if (relative !== null && slice.drop.has(key)) {
      selection.kept.add(key);
      return false;
    }
    if (slice.shard === null || id === null) return true;
    const assigned = relative === null ? undefined : slice.assigned.get(key);
    if (assigned !== undefined) return assigned === slice.shard.index;
    return hashShard(key, slice.shard.count) === slice.shard.index;
  };
  specifications.getRelevantTestSpecifications = async function filtered(...args) {
    const specs = await original.apply(this, args);
    return Array.isArray(specs) ? specs.filter(keep) : specs;
  };
  // On the main config: `configOverride` does not reach the empty-run check.
  vitest.config.passWithNoTests = true;
  return selection;
}

/** The part header's shard of a run with `selection`: Squeal's `i/n`, with the count left out. */
function selectedShard(selection) {
  const shard = selection.shard ?? { index: 1, count: 1 };
  const kept = selection.kept.size;
  return kept > 0
    ? { index: shard.index, count: shard.count, kept }
    : { index: shard.index, count: shard.count };
}

module.exports = { SELECT_VARIABLE, applySelect, hashShard, readSlice, selectedShard };
