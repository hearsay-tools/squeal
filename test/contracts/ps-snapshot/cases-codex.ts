import { chmodSync, mkdirSync, rmSync } from "node:fs";
import { join } from "node:path";
import type { PsPlaces } from "../../../src/core/ps/model.js";
import {
  REQUIRED_ENTRIES,
  type RuntimeFile,
  serializeManifest,
} from "../../../src/harness/codex/adapter/manifest.js";
import { daemonProcess } from "../../ps/fixture-stores.js";
import { Host, put } from "./common.js";
import type { Built, SnapshotCase } from "./host.js";

/*
 * Row 032-23: the version Codex installs now (`flags.ts` `installedOf`,
 * `codexRuntimeVersion`), which decides `older`. Every daemon here is
 * 0.1.100, runs in a folder that is no repository (no lock, no store) and
 * has no consumer, so its `older` flag names the installed version, or
 * `unknown` says none can be read. A legacy plugin installs its cache
 * version; a fixed plugin (hooks, and a seed or no root CLI) the runtime of
 * `runtime/current.json` or its seed, each checked by `checkRoot`
 * (canonical `runtime.json`, inventory, plugin manifest, Node floor,
 * required files). Every floor met is `0.0.1`, met on any Node; the one
 * unmet is `99.0.0` (`codex-runtime-node-floor`), unmet on any Node.
 */

const DAEMON = "0.1.100";
const ZERO_SHA = "0".repeat(64);
const LAUNCHER = "bin/squeal-launcher";

type Files = Record<string, RuntimeFile>;

/** The inventory of a runtime root: every required entry, the launcher 0755. */
function inventory(): Files {
  const files: Files = {};
  for (const path of REQUIRED_ENTRIES)
    files[path] = { sha256: ZERO_SHA, mode: path === LAUNCHER ? 0o755 : 0o644 };
  return files;
}

/** `runtime.json` in its canonical form. */
const manifestText = (version: string, nodeFloor = "0.0.1", files = inventory()): string =>
  serializeManifest({ schema: 1, version, nodeFloor, files });

/** A complete runtime root at `dir` (relative to the host): its files, plugin manifest and `runtime.json`. */
function runtime(base: string, dir: string, version: string, nodeFloor = "0.0.1"): void {
  for (const path of REQUIRED_ENTRIES) put(base, join(dir, path));
  put(base, join(dir, ".codex-plugin/plugin.json"), JSON.stringify({ name: "squeal", version }));
  put(base, join(dir, "runtime.json"), manifestText(version, nodeFloor));
}

const CODEX = "home/.codex/plugins";
/** The fixed adapter's cache folder of `marketplace`. */
const adapterOf = (m: string) => `${CODEX}/cache/${m}/squeal/1.0.4`;
/** The adapter's plugin data folder of `marketplace`. */
const dataOf = (m: string) => `${CODEX}/data/squeal-${m}`;

interface Fixed {
  /** `runtime/current.json`'s text; absent: none. */
  readonly current?: string;
  /** A complete runtime under `versions/<version>`. */
  readonly versions?: readonly string[];
  /** The seed's version; `null`: an empty seed folder; absent: no seed. */
  readonly seed?: string | null;
  /** The adapter's root CLI too. */
  readonly cli?: boolean;
  /** The adapter's own `.codex-plugin/plugin.json` text. */
  readonly adapter?: string;
}

const current = (version: string) => `${JSON.stringify({ schema: 1, version })}\n`;

/** The script of a Codex daemon of `marketplace` and its fixed plugin. */
function fixedPlugin(h: Host, m: string, o: Fixed): string {
  const { base } = h;
  const adapter = adapterOf(m);
  put(base, `${adapter}/hooks/hooks.json`, "{}\n");
  if (o.cli === true) put(base, `${adapter}/dist/cli/squeal.mjs`);
  if (o.adapter !== undefined) put(base, `${adapter}/.codex-plugin/plugin.json`, o.adapter);
  if (o.seed === null) mkdirSync(join(base, adapter, "seed"), { recursive: true });
  else if (o.seed !== undefined) runtime(base, `${adapter}/seed`, o.seed);
  if (o.current !== undefined) put(base, `${dataOf(m)}/runtime/current.json`, o.current);
  for (const v of o.versions ?? []) runtime(base, `${dataOf(m)}/versions/${v}`, v);
  return h.script("codex", DAEMON, m);
}

/** Daemon `pid` of `script`, in the folder `plain` that is no repository. */
function daemon(h: Host, pid: number, script: string, root = join(h.base, "plain")): void {
  h.process(daemonProcess({ pid, root, script, ageS: 600 }));
}

function codexRuntimes(base: string, places: PsPlaces): Built {
  const h = new Host(base, places);
  mkdirSync(join(base, "plain"));
  // A legacy plugin: hooks and its root CLI, no seed: its cache version.
  daemon(h, 6000, fixedPlugin(h, "legacy", { cli: true, adapter: "not json" }));
  // Fixed by having no root CLI; no seed: the current runtime.
  const noSeed = { current: current("0.1.500"), versions: ["0.1.500"], adapter: "{}" };
  daemon(h, 6010, fixedPlugin(h, "no-seed", noSeed));
  // Fixed by its seed beside a root CLI; the seed is newer than the current runtime.
  const m6020 = "seed-newer";
  daemon(
    h,
    6020,
    fixedPlugin(h, m6020, {
      current: current("0.1.500"),
      versions: ["0.1.500"],
      seed: "0.1.600",
      cli: true,
      adapter: JSON.stringify({ name: "squeal", version: "1.0.4" }),
    }),
  );
  // Session pins: one of 0.1.500, one of a version with no runtime, one that is no pin, a note.
  const sessions = `${dataOf(m6020)}/runtime/sessions`;
  const pin = (sessionId: string, version: string) =>
    `${JSON.stringify({ schema: 1, sessionId, version })}\n`;
  put(base, `${sessions}/${"a".repeat(64)}.json`, pin("s-1", "0.1.500"));
  put(base, `${sessions}/${"b".repeat(64)}.json`, pin("s-2", "0.1.450"));
  put(base, `${sessions}/${"c".repeat(64)}.json`, "{");
  put(base, `${sessions}/notes.txt`, "");
  // The seed is older than the current runtime.
  const older = { current: current("0.1.600"), versions: ["0.1.600"], seed: "0.1.500" };
  daemon(h, 6030, fixedPlugin(h, "seed-older", { ...older, adapter: '{"version":5}' }));
  // No runtime selected: the seed.
  daemon(h, 6040, fixedPlugin(h, "seed-only", { seed: "0.1.550" }));
  // The selected runtime is gone and the seed folder is empty: none.
  daemon(h, 6050, fixedPlugin(h, "neither", { current: current("0.1.500"), seed: null }));
  // `current.json` names no plain version: the seed.
  const invalid = `${JSON.stringify({ schema: 1, version: "x" })}\n`;
  daemon(h, 6060, fixedPlugin(h, "current-invalid", { current: invalid, seed: "0.1.560" }));
  // `current.json` cannot be read: the seed.
  const m6070 = "current-unreadable";
  daemon(h, 6070, fixedPlugin(h, m6070, { current: current("0.1.500"), seed: "0.1.570" }));
  chmodSync(join(base, dataOf(m6070), "runtime/current.json"), 0);
  return { cwd: base, roots: ["plain"], locks: h.locks };
}

/** `runtime.json` texts `parseManifest` refuses, by marketplace. */
function refusedManifests(): Record<string, string> {
  const files = inventory();
  const without = { ...files };
  delete without["skills/squeal/SKILL.md"];
  const odd = (path: string, entry: unknown = { sha256: ZERO_SHA, mode: 0o644 }) =>
    `${JSON.stringify({ schema: 1, version: "0.1.500", nodeFloor: "0.0.1", files: { ...files, [path]: entry } }, null, 2)}\n`;
  return {
    "not-json": "{",
    "schema-2": `${JSON.stringify({ schema: 2, version: "0.1.500" })}\n`,
    "not-plain": manifestText("0.1"),
    "floor-short": manifestText("0.1.500", "22"),
    "files-list": `${JSON.stringify({ schema: 1, version: "0.1.500", nodeFloor: "0.0.1", files: [] })}\n`,
    "path-manifest": odd("runtime.json"),
    "path-backslash": odd("dist\\x.mjs"),
    "path-absolute": odd("/x.mjs"),
    "path-empty-segment": odd("dist//x.mjs"),
    "path-dot": odd("./x.mjs"),
    "path-parent": odd("dist/../x.mjs"),
    "no-sha": odd("extra.txt", { mode: 0o644 }),
    "short-sha": odd("extra.txt", { sha256: "abc", mode: 0o644 }),
    "entry-list": odd("extra.txt", []),
    "no-mode": odd("extra.txt", { sha256: ZERO_SHA }),
    "mode-600": odd("extra.txt", { sha256: ZERO_SHA, mode: 0o600 }),
    "missing-entry": manifestText("0.1.500", "0.0.1", without),
    "launcher-644": manifestText("0.1.500", "0.0.1", {
      ...files,
      [LAUNCHER]: { sha256: ZERO_SHA, mode: 0o644 },
    }),
    "not-canonical": `${JSON.stringify({ schema: 1, version: "0.1.500", nodeFloor: "0.0.1", files })}\n`,
  };
}

/**
 * Fixed plugins without a seed whose selected runtime 0.1.500 `checkRoot`
 * refuses: each daemon's installed version is unknown.
 */
function codexRefused(base: string, places: PsPlaces): Built {
  const h = new Host(base, places);
  mkdirSync(join(base, "plain"));
  let pid = 6100;
  const refuse = (m: string, change: (dir: string) => void) => {
    const script = fixedPlugin(h, m, { current: current("0.1.500"), versions: ["0.1.500"] });
    change(`${dataOf(m)}/versions/0.1.500`);
    daemon(h, pid, script);
    pid += 1;
  };
  for (const [m, text] of Object.entries(refusedManifests()))
    refuse(m, (dir) => put(base, `${dir}/runtime.json`, text));
  refuse("no-manifest", (dir) => removeFile(base, `${dir}/runtime.json`));
  refuse("no-plugin", (dir) => removeFile(base, `${dir}/.codex-plugin/plugin.json`));
  refuse("plugin-not-json", (dir) => put(base, `${dir}/.codex-plugin/plugin.json`, "{"));
  refuse("plugin-other", (dir) =>
    put(
      base,
      `${dir}/.codex-plugin/plugin.json`,
      JSON.stringify({ name: "other", version: "0.1.500" }),
    ),
  );
  refuse("plugin-differs", (dir) =>
    put(
      base,
      `${dir}/.codex-plugin/plugin.json`,
      JSON.stringify({ name: "squeal", version: "0.1.501" }),
    ),
  );
  // Both manifests name 0.1.501 in the folder of 0.1.500.
  refuse("not-expected", (dir) => runtime(base, dir, "0.1.501"));
  refuse("entry-folder", (dir) => {
    removeFile(base, `${dir}/dist/runtime.mjs`);
    mkdirSync(join(base, dir, "dist/runtime.mjs"));
  });
  return { cwd: base, roots: ["plain"], locks: h.locks };
}

function removeFile(base: string, path: string): void {
  rmSync(join(base, path));
}

/**
 * A selected runtime whose Node floor, 99.0.0, no Node meets, and a seed of
 * 0.1.400 whose floor every Node meets: TypeScript compares the floors with
 * the running Node's version, refuses the runtime and takes the seed, on any
 * Node.
 */
function codexNodeFloor(base: string, places: PsPlaces): Built {
  const h = new Host(base, places);
  mkdirSync(join(base, "plain"));
  const m = "floor";
  const script = fixedPlugin(h, m, { current: current("0.1.500"), seed: "0.1.400" });
  runtime(base, `${dataOf(m)}/versions/0.1.500`, "0.1.500", "99.0.0");
  daemon(h, 6200, script);
  return { cwd: base, roots: ["plain"], locks: h.locks };
}

export const CODEX_CASES: readonly SnapshotCase[] = [
  { name: "codex-runtimes", argv: ["--json"], build: codexRuntimes },
  { name: "codex-runtimes-refused", argv: ["--json"], build: codexRefused },
  { name: "codex-runtime-node-floor", argv: ["--json"], build: codexNodeFloor },
];
