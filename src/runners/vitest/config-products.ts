import { createHash } from "node:crypto";
import { realpathSync } from "node:fs";
import { compare } from "../../core/fs/compare.js";
import type { HostLoads } from "../../core/runner-host/protocol.js";
import type { AbsolutePath } from "../../core/types/common.js";
import type { ConfigChildren } from "./config-children.js";
import { Look } from "./config-looks.js";
import type { ConfigReads } from "./config-reads.js";

/*
 * Row 032-1360: a file that the configuration reads and then makes anew, as a
 * generator that puts the time into it. No load of it would ever be true. After
 * `LOADS` of them in a row it is the configuration's product and no input.
 *
 * An edit may not look like that. So each of the loads must have read what the
 * one before had left, and one of the processes that the configuration started
 * must have been there as the file was written. A load that leaves the file as
 * it was, or another configuration, starts the count again.
 */
const LOADS = 3;

interface Products {
  /** Without what is a product. */
  readonly reads: ConfigReads;
  /** For the process after this one. */
  readonly loads: HostLoads | undefined;
  /** What is a product. */
  readonly made: readonly AbsolutePath[];
}

/** `configs`: the configuration's own files. `before`: what the load before this one said. */
export function productsOf(
  reads: ConfigReads,
  configs: ReadonlySet<AbsolutePath>,
  before: HostLoads | undefined,
  children: ConfigChildren,
): Products {
  const config = digest(configs);
  const earlier = before?.config === config ? before.files : {};
  const files: Record<string, HostLoads["files"][string]> = {};
  for (const [file, looks] of reads.looks) {
    const moved = looks.filter((look) => !look.holds(reads.made));
    if (moved.length === 0 || !children.wrote(file)) continue;
    const prior = earlier[file];
    // A later call of the same load can have read what the configuration made in between.
    const first = new Map(looks.toReversed().map((look) => [look.kind, look]));
    const follows = moved.every(
      ({ kind }) => prior?.left[kind] === first.get(kind)?.read(reads.made),
    );
    files[file] = {
      left: Object.fromEntries(moved.map((look) => [look.kind, look.left(reads.made)])),
      times: prior !== undefined && follows ? Math.min(prior.times + 1, LOADS) : 1,
    };
  }
  const made = (Object.keys(files) as AbsolutePath[]).filter(
    (file) => files[file]?.times === LOADS,
  );
  const loads = Object.keys(files).length === 0 ? undefined : { config, files };
  return { reads: made.length === 0 ? reads : without(reads, made), loads, made };
}

function without(reads: ConfigReads, made: readonly AbsolutePath[]): ConfigReads {
  const gone = new Set(made);
  // A link is read by both names, and only its own was asked for.
  for (const file of made) {
    const real = realpathSync(file) as AbsolutePath;
    if ((reads.looks.get(real) ?? []).length === 0) gone.add(real);
  }
  const set = (files: ReadonlySet<AbsolutePath>) =>
    new Set([...files].filter((file) => !gone.has(file)));
  const map = <T>(files: ReadonlyMap<AbsolutePath, T>) =>
    new Map([...files].filter(([file]) => !gone.has(file)));
  return {
    files: set(reads.files),
    present: set(reads.present),
    listed: map(reads.listed),
    kept: set(reads.kept),
    made: reads.made,
    looks: map(reads.looks),
    apart: map(reads.apart),
    by: map(reads.by),
  };
}

function digest(configs: ReadonlySet<AbsolutePath>): string {
  const files = [...configs].sort(compare).map((file) => {
    const look = new Look(file, "bytes", "", false);
    return `${file}\0${look.read(new Set())}`;
  });
  return createHash("sha1").update(files.join("\0")).digest("hex");
}
