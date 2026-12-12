import { COMMAND_LINE_PATH_BYTES, commandLineBytes } from "../../../src/core/fs/command-line.js";
import { byteName, namesBelow } from "../../../src/core/fs/git-names.js";
import { listingDirectories, listingPathspecs } from "../../../src/core/run-evidence/listings.js";
import { treeMembers, treePathspecs } from "../../../src/core/runner-host/remote/tree.js";
import type { AbsolutePath, RelativePath } from "../../../src/core/types/common.js";
import type { TestFileRef } from "../../../src/core/types/keys.js";
import { pytestPath, split } from "../../../src/runners/pytest/run/batches.js";

/*
 * Row 018-111 for spec 032 D13: what TypeScript puts on one command line
 * for a list of paths, as pure functions of the list. Each case writes its
 * input in full; `COMMAND_LINE_PATH_BYTES` (16 KiB, each path its UTF-8
 * bytes and one) is a constant no caller injects, so the cases cross it by
 * their paths, multi-byte names among them.
 */

export type Kind = "listing-pathspecs" | "pytest-argv" | "tree-paths" | "tree-members";

export interface PathBoundsCase {
  readonly kind: Kind;
  readonly name: string;
  readonly input: unknown;
  readonly output: unknown;
}

/**
 * `count` names `<stem><i>-` and a multi-byte filling (`ż`, two bytes,
 * then `a` for an odd byte), plus `suffix`, whose `commandLineBytes` of
 * `prefix + name` add up to exactly `total`.
 */
export function filling(
  count: number,
  total: number,
  { stem = "d", prefix = "", suffix = "" } = {},
): string[] {
  const names: string[] = [];
  let left = total;
  for (let i = 0; i < count; i++) {
    const head = `${stem}${i}-`;
    const share = Math.floor(left / (count - i));
    const fill = share - commandLineBytes(`${prefix}${head}${suffix}`);
    if (fill < 0) throw new Error(`filling: ${share} bytes cannot hold ${head}`);
    names.push(`${head}${"ż".repeat(Math.floor(fill / 2))}${"a".repeat(fill % 2)}${suffix}`);
    left -= share;
  }
  return names;
}

const numbered = (count: number, make: (i: number) => string) =>
  Array.from({ length: count }, (_, i) => make(i));

// listing-pathspecs: `listingMoves` (src/core/run-evidence/listings.ts).

function listingCase(name: string, listings: readonly string[]): PathBoundsCase {
  const directories = listingDirectories(listings as RelativePath[]);
  return {
    kind: "listing-pathspecs",
    name,
    input: { listings },
    output: { directories, pathspecs: listingPathspecs(directories) },
  };
}

const LISTINGS: PathBoundsCase[] = [
  listingCase("few", ["lib/", "./", "zażółć/", "日本/テスト/", "data/[x]/", "lib/"]),
  listingCase(
    "100 directories",
    numbered(100, (i) => `m/${i}/`),
  ),
  listingCase(
    "101 directories",
    numbered(101, (i) => `m/${i}/`),
  ),
  listingCase(
    "16 KiB exactly",
    filling(50, COMMAND_LINE_PATH_BYTES).map((d) => `${d}/`),
  ),
  listingCase(
    "16 KiB and 1 byte",
    filling(50, COMMAND_LINE_PATH_BYTES + 1).map((d) => `${d}/`),
  ),
];

// pytest-argv: `runPytest`'s batches (src/runners/pytest/run/run.ts, batches.ts).

interface PytestInput {
  readonly root: string;
  readonly cwd: string;
  readonly batchSize: number;
  readonly files: readonly string[];
  readonly alone?: readonly string[];
}

function pytestCase(name: string, input: PytestInput): PathBoundsCase {
  const refs: TestFileRef[] = input.files.map((path) => ({
    project: "p",
    path: path as RelativePath,
  }));
  const alone = new Set(input.alone ?? []);
  const pathOf = (f: TestFileRef) => pytestPath(input.root as AbsolutePath, input.cwd, f);
  const batches = split(refs, input.batchSize, pathOf, (f) => alone.has(f.path));
  return {
    kind: "pytest-argv",
    name,
    input,
    output: { batches: batches.map((b) => b.map(pathOf)) },
  };
}

const tests = (count: number) => numbered(count, (i) => `tests/test_ż${i}.py`);

const PYTEST: PathBoundsCase[] = [
  pytestCase("batch size 5", { root: "/w", cwd: "/w", batchSize: 5, files: tests(12) }),
  pytestCase("cwd below the root", {
    root: "/w",
    cwd: "/w/py",
    batchSize: 5,
    files: ["py/tests/test_zażółć.py", "py/tests/test_日本.py", "other/test_x.py"],
  }),
  pytestCase("a file alone", {
    root: "/w",
    cwd: "/w",
    batchSize: 2,
    files: tests(5),
    alone: ["tests/test_ż1.py"],
  }),
  pytestCase("16 KiB exactly", {
    root: "/w",
    cwd: "/w",
    batchSize: 1000,
    files: filling(64, COMMAND_LINE_PATH_BYTES, { stem: "tests/test_", suffix: ".py" }),
  }),
  pytestCase("16 KiB and 1 byte", {
    root: "/w",
    cwd: "/w",
    batchSize: 1000,
    files: filling(64, COMMAND_LINE_PATH_BYTES + 1, { stem: "tests/test_", suffix: ".py" }),
  }),
  pytestCase("one path past the bound alone", {
    root: "/w",
    cwd: "/w",
    batchSize: 10,
    files: [
      "tests/test_a.py",
      `tests/test_${"ż".repeat(COMMAND_LINE_PATH_BYTES / 2)}.py`,
      "tests/test_b.py",
    ],
  }),
];

// tree-paths: the remote tree's `treePathsFor` (src/core/runner-host/remote/tree.ts).

function treeCase(name: string, paths: readonly string[]): PathBoundsCase {
  return {
    kind: "tree-paths",
    name,
    input: { paths },
    output: { pathspecs: treePathspecs(paths) },
  };
}

const TREE: PathBoundsCase[] = [
  treeCase("few", [
    "src/a.ts",
    "src/[id].ts",
    "zażółć.ts",
    "../out",
    "/abs",
    ".git/HEAD",
    "src/a.ts",
  ]),
  treeCase(
    "256 paths",
    numbered(256, (i) => `f${i}`),
  ),
  treeCase(
    "257 paths",
    numbered(257, (i) => `f${i}`),
  ),
  treeCase("16 KiB exactly", filling(64, COMMAND_LINE_PATH_BYTES, { prefix: ":(literal)" })),
  treeCase("16 KiB and 1 byte", filling(64, COMMAND_LINE_PATH_BYTES + 1, { prefix: ":(literal)" })),
];

// tree-members: which asked paths `treePathsFor` answers as part of the tree, from git's names
// as raw bytes (review 0.1.806 B1). `listed` is what git lists for the whole tree: tracked, and
// untracked but not ignored. Within the caps git is asked with literal pathspecs and lists the
// names equal to or below an asked path; past them it lists every name.

/** `bad-<ff>.txt`: a tracked name no UTF-8 reads, which decodes to the ignored `bad-\uFFFD.txt`. */
const RAW_BAD = Buffer.concat([Buffer.from("bad-"), Buffer.from([0xff]), Buffer.from(".txt")]);

const LISTED: readonly Buffer[] = [
  Buffer.from(".gitignore"),
  RAW_BAD,
  Buffer.from("src/zażółć.ts"),
  Buffer.from("日本/テスト.ts"),
  Buffer.from("new-ż.ts"),
  Buffer.from("\uFFFD-valid.txt"),
];

/** The ignored valid path, valid multi-byte paths, a directory, a missing file and a lone surrogate. */
const MEMBER_ASKED = [
  "bad-\uFFFD.txt",
  "src/zażółć.ts",
  "new-ż.ts",
  "日本/テスト.ts",
  "src",
  "gone.ts",
  "\uD800-valid.txt",
];

function membersCase(name: string, paths: readonly string[]): PathBoundsCase {
  const whole = LISTED.map((bytes) => bytes.toString("latin1"));
  const specs = treePathspecs(paths);
  const asked = new Set(paths.flatMap((path) => byteName(path) ?? []));
  const names = specs === null ? whole : namesBelow(whole, asked);
  return {
    kind: "tree-members",
    name,
    input: { listedHex: LISTED.map((bytes) => bytes.toString("hex")), paths },
    output: { wholeTree: specs === null, members: [...treeMembers(paths, new Set(names))] },
  };
}

/** `MEMBER_ASKED` and missing names whose literal pathspecs add up to exactly `total` bytes. */
function membersAt(total: number): string[] {
  const used = MEMBER_ASKED.reduce((sum, path) => sum + commandLineBytes(`:(literal)${path}`), 0);
  return [...MEMBER_ASKED, ...filling(58, total - used, { prefix: ":(literal)" })];
}

const MEMBERS: PathBoundsCase[] = [
  membersCase("few", MEMBER_ASKED),
  membersCase("16 KiB exactly", membersAt(COMMAND_LINE_PATH_BYTES)),
  membersCase("16 KiB and 1 byte", membersAt(COMMAND_LINE_PATH_BYTES + 1)),
  membersCase("257 paths", [
    ...MEMBER_ASKED,
    ...numbered(257 - MEMBER_ASKED.length, (i) => `m/${i}`),
  ]),
];

/** Every case, in the file's order. */
export const PATH_BOUNDS_CASES: readonly PathBoundsCase[] = [
  ...LISTINGS,
  ...PYTEST,
  ...TREE,
  ...MEMBERS,
];
