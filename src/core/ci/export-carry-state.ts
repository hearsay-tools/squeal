import { compare } from "../fs/compare.js";
import { failureOf, textOf } from "../shared/git.js";
import { OBSERVED_MAPS, type ResultsBundle } from "../store/transfer-bundle.js";
import type { AbsolutePath, RelativePath } from "../types/common.js";
import {
  CONFIG_FILE,
  configTriggerHash,
  inputsOfConfig,
  isInvalid,
  isTriggerPath,
  parseConfig,
  type ToTree,
} from "./select-compare.js";
import { blobText, git, LOCAL_TIMEOUT_MS } from "./select-load.js";
import type { CarryState } from "./select-types.js";

/*
 * Spec 018 D40 item 1 (row 018-93): the `carryState` of an export, read
 * from one `git ls-tree -r -t HEAD` and the committed `squeal.config.json`,
 * so `ci select` (row 018-91, `carryComparison`) can compare the export
 * with a later commit after this one is gone. Object ids only: no content,
 * no absolute path (D2).
 */

/**
 * `HEAD`'s files and directories with their object ids, and its committed
 * config, in the shape `ci select` reads `--to` (`ToTree`); or why not.
 */
export async function headTree(root: AbsolutePath): Promise<ToTree | string> {
  const commit = textOf(await git(root, ["rev-parse", "--verify", "--quiet", "HEAD^{commit}"]));
  if (commit === null || commit === "") return "HEAD names no commit";
  const listed = await git(root, ["ls-tree", "-r", "-t", "-z", "--full-tree", commit]);
  if (listed.code !== 0) return failureOf(listed, LOCAL_TIMEOUT_MS);
  const files = new Map<RelativePath, string>();
  const trees = new Map<RelativePath, string>();
  for (const line of listed.stdout.toString("utf8").split("\0")) {
    const tab = line.indexOf("\t");
    if (tab === -1) continue;
    const [, type, oid] = line.slice(0, tab).split(" ");
    const path = line.slice(tab + 1);
    if (type === "tree") trees.set(`${path}/`, oid as string);
    else files.set(path, oid as string);
  }
  const top = textOf(await git(root, ["rev-parse", `${commit}^{tree}`]));
  if (top === null || top === "") return `cannot read the tree of ${commit}`;
  trees.set("./", top);
  const config = await blobText(root, files.get(CONFIG_FILE));
  return { commit, files, trees, config: parseConfig(config) };
}

const isListing = (path: RelativePath) => path.endsWith("/");

/** Every path `bundle` names as an input: closures, observed reads, runner and start-up files. */
function referenced(bundle: ResultsBundle): Set<RelativePath> {
  const paths = new Set<RelativePath>();
  for (const file of bundle.testFiles) {
    paths.add(file.path);
    for (const path of file.closure?.paths ?? []) paths.add(path);
    for (const map of OBSERVED_MAPS) for (const path of file.observed[map] ?? []) paths.add(path);
  }
  for (const env of bundle.environments) {
    for (const [path] of env.descriptor?.files ?? []) paths.add(path);
  }
  for (const startup of bundle.observedStartup) for (const path of startup.paths) paths.add(path);
  return paths;
}

/**
 * The `carryState` of `bundle` at `tree`, or why the config makes none.
 * `blobs` holds every tracked file, so a reader tells a file added since
 * from one it was not told of (the coordinator, 2026-12-11), and `null`
 * for each referenced path absent here; `trees` holds each referenced
 * listing present here and the root `./`, so an absent listing reads as
 * changed.
 */
export function carryStateOf(bundle: ResultsBundle, tree: ToTree): CarryState | string {
  if (isInvalid(tree.config)) return tree.config.invalid;
  const policyInputs = inputsOfConfig(tree.config.config);
  if (typeof policyInputs === "string") return `${CONFIG_FILE}: ${policyInputs}`;
  const blobs: Record<RelativePath, string | null> = Object.create(null);
  for (const [path, oid] of tree.files) blobs[path] = oid;
  const trees: Record<RelativePath, string> = Object.create(null);
  trees["./"] = tree.trees.get("./") as string;
  for (const path of referenced(bundle)) {
    if (!isListing(path)) {
      if (!tree.files.has(path)) blobs[path] = null;
      continue;
    }
    const oid = tree.trees.get(path);
    if (oid !== undefined) trees[path] = oid;
  }
  const triggers: Record<RelativePath, string> = Object.create(null);
  for (const [path, oid] of tree.files) if (isTriggerPath(path)) triggers[path] = oid;
  return {
    blobs: sorted(blobs),
    trees: sorted(trees),
    triggers: sorted(triggers),
    configHash: configTriggerHash(tree.config.config),
    policyInputs,
  };
}

/** `map` with its keys in `compare` order, so an export of one checkout is one text. */
function sorted<T>(map: Record<string, T>): Record<string, T> {
  const out: Record<string, T> = Object.create(null);
  for (const key of Object.keys(map).sort(compare)) out[key] = map[key] as T;
  return out;
}
