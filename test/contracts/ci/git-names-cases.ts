import { mkdirSync, writeFileSync } from "node:fs";
import { listingsBelowHere } from "../../../src/core/ci/inputs.js";
import { fitsPathspecs } from "../../../src/core/fs/git-names.js";
import { trackedRewrites } from "../../../src/core/scheduler/rewritten-reads.js";
import type { AbsolutePath } from "../../../src/core/types/common.js";
import { git, initRepo, tempDir } from "../../hash/git-repo.js";
import type { ContractLine } from "./line.js";

/*
 * Row 018-108 (review 0.1.804 B1): git's names are compared by their
 * bytes, so a tracked name holding a byte no UTF-8 reads (`bad-<ff>.txt`)
 * never passes for the untracked `bad-�.txt` it decodes to, with the
 * paths asked on git's command line (100 or fewer) or past the limit (101,
 * where git lists everything). The limit (`PATHSPEC_LIMIT` in
 * `git-names.ts`, 100 paths and 16 KiB) is a constant no caller injects;
 * these cases cross it by count. Linux only: macOS and Windows refuse a
 * name that is no UTF-8.
 */

/** A file of the tree: its path's bytes as hex, and whether git tracks it. */
interface Entry {
  readonly pathHex: string;
  readonly tracked: boolean;
}

const hex = (path: string) => Buffer.from(path, "latin1").toString("hex");
const utf8 = (path: string) => Buffer.from(path, "utf8").toString("hex");

/**
 * Tracked: `data/x.txt`, `bad-<ff>.txt`, `odd-<ff>/deep/file` and
 * `fixtures/<ff>/x.txt`. Untracked beside them: `bad-�.txt` and
 * `odd-�/own.txt`. Every file holds `x\n`.
 */
const TREE: readonly Entry[] = [
  { pathHex: utf8("data/x.txt"), tracked: true },
  { pathHex: hex("bad-\xff.txt"), tracked: true },
  { pathHex: hex("odd-\xff/deep/file"), tracked: true },
  { pathHex: hex("fixtures/\xff/x.txt"), tracked: true },
  { pathHex: utf8("bad-�.txt"), tracked: false },
  { pathHex: utf8("odd-�/own.txt"), tracked: false },
];

const SCRATCH = "bad-�.txt";
const ODD = "odd-�";

/** `first`, then `m/<i>` paths, none a file, up to `count`. */
const padded = (first: readonly string[], count: number) => [
  ...first,
  ...Array.from({ length: count - first.length }, (_, i) => `m/${i}`),
];

type Call =
  | { readonly call: "trackedRewrites"; readonly rewritten: readonly (readonly string[])[] }
  | {
      readonly call: "listingsBelowHere";
      readonly directories: readonly string[];
      readonly below: readonly string[];
    };

const rewrites = (rewritten: readonly (readonly string[])[]): Call => ({
  call: "trackedRewrites",
  rewritten,
});
const listings = (directories: readonly string[]): Call => ({
  call: "listingsBelowHere",
  directories,
  below: [ODD, "fixtures"],
});

export const GIT_NAMES_CASES: readonly { name: string; call: Call }[] = [
  { name: "rewrites-2", call: rewrites([[SCRATCH, "data/x.txt"]]) },
  { name: "rewrites-100", call: rewrites([padded([SCRATCH, "data/x.txt"], 100)]) },
  { name: "rewrites-101", call: rewrites([padded([SCRATCH, "data/x.txt"], 101)]) },
  // One observation's answer does not move when another pushes the paths asked past the limit.
  {
    name: "rewrites-beside-201",
    call: rewrites([[SCRATCH, "data/x.txt"], padded([], 200).map((p) => `n/${p}`)]),
  },
  { name: "listings-2", call: listings([ODD, "fixtures"]) },
  { name: "listings-100", call: listings(padded([ODD, "fixtures"], 100)) },
  { name: "listings-101", call: listings(padded([ODD, "fixtures"], 101)) },
];

/** A repository holding `TREE`: the tracked files committed, the others written after. */
function build(tree: readonly Entry[]): { root: string; cleanup: () => void } {
  const { path: root, cleanup } = tempDir("squeal-contract-ci-names-");
  initRepo(root, {});
  const write = (entry: Entry) => {
    const path = Buffer.concat([Buffer.from(`${root}/`), Buffer.from(entry.pathHex, "hex")]);
    mkdirSync(parentOf(path), { recursive: true });
    writeFileSync(path, "x\n");
  };
  for (const entry of tree.filter((e) => e.tracked)) write(entry);
  git(root, ["add", "--all"]);
  git(root, ["commit", "-qm", "bytes"]);
  for (const entry of tree.filter((e) => !e.tracked)) write(entry);
  return { root, cleanup };
}

/** The directory of `path`, its bytes kept. */
function parentOf(path: Buffer): Buffer {
  return path.subarray(0, path.lastIndexOf(0x2f));
}

/** What `call` gives over `TREE`. */
export async function gitNamesLine({
  name,
  call,
}: (typeof GIT_NAMES_CASES)[number]): Promise<ContractLine> {
  const { root, cleanup } = build(TREE);
  try {
    const at = root as AbsolutePath;
    if (call.call === "trackedRewrites") {
      const asked = [...new Set(call.rewritten.flat())];
      return {
        kind: "git-names",
        name,
        input: { tree: TREE, ...call },
        output: {
          pathspecs: fitsPathspecs(asked),
          tracked: await trackedRewrites(
            at,
            call.rewritten.map((rewritten) => ({ rewritten })),
          ),
        },
      };
    }
    const below = await listingsBelowHere(at, call.directories);
    return {
      kind: "git-names",
      name,
      input: { tree: TREE, ...call },
      output: {
        pathspecs: fitsPathspecs(call.directories),
        below: Object.fromEntries(call.below.map((d) => [d, below(d)])),
      },
    };
  } finally {
    cleanup();
  }
}
