import { createHash } from "node:crypto";
import { realpathSync } from "node:fs";
import { compare } from "../../core/fs/compare.js";
import type { HostLate, HostLoads } from "../../core/runner-host/protocol.js";
import type { AbsolutePath } from "../../core/types/common.js";
import type { ConfigChildren } from "./config-children.js";
import { Look, statOf } from "./config-looks.js";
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

/*
 * A process that nobody knows of can write the file when the load is over, as
 * one that a child of the configuration left behind. Each write then starts the
 * next load. Who wrote it is not to be known, so the loads themselves tell:
 * each found the file changed within `SOON_MS` after the one before, once, and
 * everything else that it read as that one left it.
 *
 * Two kinds of edits look like that, and each of the last loads tells them from
 * such a process, as it waits for twice `SOON_MS` before it ends. A script that
 * saves the file when it has its result has none yet. And an editor that saves
 * while somebody types saves again. Only one change, and then none, is the
 * configuration's.
 *
 * Six loads in a row: the second is the first that says when it ended, the
 * third sees the first change, and three wait, so that a save which falls into
 * the right second by chance has to do so three times.
 */
export const SOON_MS = 1_000;
const WAITS_FROM = 1;
const LATE = 4;

/** When a load began, and when it ended but for its wait. */
export interface Span {
  readonly from: number;
  readonly end: number;
  readonly waited: boolean;
}

/** Whether this load is one that waits. */
export function waits(before: HostLoads | undefined, from: number): boolean {
  const late = before?.late;
  if (late === undefined) return false;
  return Object.entries(late.files).some(([file, { times }]) => {
    const at = statOf(file as AbsolutePath)?.ctimeMs;
    return times >= WAITS_FROM && at !== undefined && (at <= late.end + SOON_MS || at >= from);
  });
}

interface Products {
  /** Without what is a product. */
  readonly reads: ConfigReads;
  /** For the process after this one. */
  readonly loads: HostLoads | undefined;
  /** What is a product. */
  readonly made: readonly AbsolutePath[];
  /** Of these, what changed after the load. Nothing of the configuration's is to come, so the next change is an edit. */
  readonly settled: readonly AbsolutePath[];
}

/** `configs`: the configuration's own files. `before`: what the load before this one said. */
export function productsOf(
  reads: ConfigReads,
  configs: ReadonlySet<AbsolutePath>,
  before: HostLoads | undefined,
  children: ConfigChildren,
  span?: Span,
): Products {
  const config = digest(configs);
  const same = before?.config === config ? before : undefined;
  const earlier = same?.files ?? {};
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
  const own = (Object.keys(files) as AbsolutePath[]).filter((file) => files[file]?.times === LOADS);
  const late = span && lateOf(reads, same?.late, span, new Set(Object.keys(files)));
  const settled = span && late ? settledOf(reads, late, span).filter((f) => !own.includes(f)) : [];
  const made = [...own, ...settled];
  const none = Object.keys(files).length === 0 && late === undefined;
  const loads = none ? undefined : { config, files, ...(late && { late }) };
  return { reads: made.length === 0 ? reads : without(reads, made), loads, made, settled };
}

/** What this load found changed since `before`, and what the next one has to know. `known`: who changes these is known. */
function lateOf(
  reads: ConfigReads,
  before: HostLate | undefined,
  span: Span,
  known: ReadonlySet<string>,
): HostLate {
  const files: Record<string, HostLate["files"][string]> = {};
  const rest: string[] = [];
  let other = false;
  for (const [file, [look]] of reads.looks) {
    if (look === undefined) continue;
    const at = look.blob ? look.changed : undefined;
    if (at === undefined) rest.push(`${file}\0${look.kind}\0${look.read(reads.made)}`);
    if (at === undefined || !look.blob || before === undefined || at <= before.from) continue;
    const prior = before.files[file];
    other ||= at > before.end + SOON_MS;
    if (!known.has(file) && prior?.read !== look.blob)
      files[file] = { read: look.blob, times: Math.min((prior?.times ?? 0) + 1, LATE) };
  }
  const found = createHash("sha1").update(rest.sort(compare).join("\0")).digest("hex");
  other ||= found !== before?.rest;
  return { from: span.from, end: span.end, rest: found, files: other ? {} : files };
}

/** Of `late`, what changed once more in the wait of this load, and then no more. */
function settledOf(reads: ConfigReads, late: HostLate, { end, waited }: Span): AbsolutePath[] {
  if (!waited) return [];
  return (Object.keys(late.files) as AbsolutePath[]).filter((file) => {
    const at = statOf(file)?.ctimeMs;
    return (
      late.files[file]?.times === LATE &&
      at !== undefined &&
      at <= end + SOON_MS &&
      !(reads.looks.get(file) ?? []).every((look) => look.holds(reads.made))
    );
  });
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
