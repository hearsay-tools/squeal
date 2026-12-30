import { createHash } from "node:crypto";
import { describe, expect, it } from "vitest";
import { WorktreePaths } from "../../../src/core/fs/worktree-paths.js";
import type { AbsolutePath, RelativePath } from "../../../src/core/types/common.js";
import { observedInputs } from "../../../src/runners/observe/inputs.js";
import { recordedFile } from "../../../src/runners/observe/read.js";
import { observe } from "./helpers.js";

/*
 * Row 032-787: the key says of the worktree's `.git` only what kind it is, so
 * a result holds for that key only when the run asked for no more than that.
 */
const HEAD = "ref: refs/heads/main\n";
const TEXT = "gitdir: ../main/.git/worktrees/x\n";

function rowOf(body: string, git: "file" | "folder", links: Record<string, string> = {}) {
  const seen = observe(
    {
      "main.mjs": [
        'import * as fs from "node:fs";',
        'import { execFileSync } from "node:child_process";',
        body,
      ].join("\n"),
      ...(git === "file" ? { ".git": TEXT } : { ".git/HEAD": HEAD }),
    },
    "main.mjs",
    { links },
  );
  return seen.inputs[0];
}

describe("observedInputs: `.git` (032-787)", { timeout: 60_000 }, () => {
  it.each([
    'fs.existsSync(".git");',
    'fs.statSync(".git"); fs.lstatSync(".git"); fs.accessSync(".git");',
    'await fs.promises.stat(".git"); await fs.promises.access(".git");',
    'fs.existsSync(".git"); fs.readdirSync(".");',
  ])("a question for its presence or kind says so: %s", (body) => {
    for (const git of ["file", "folder"] as const) {
      const row = rowOf(body, git);
      expect(row?.paths).toContain(".git");
      expect(row?.gitKind).toBe(true);
    }
  });

  it.each([
    ["file", 'fs.readFileSync(".git");'],
    ["file", 'fs.statSync(".git"); await fs.promises.readFile(".git");'],
    ["file", 'fs.existsSync(".git"); fs.closeSync(fs.openSync(".git", "r"));'],
    ["file", 'fs.existsSync(".git"); fs.copyFileSync(".git", "copy");'],
    ["file", 'fs.existsSync(".git"); fs.realpathSync(".git");'],
    ["file", 'fs.existsSync(".git"); execFileSync("cat", [".git"]);'],
    ["folder", 'fs.existsSync(".git"); fs.readdirSync(".git");'],
    ["folder", 'fs.existsSync(".git"); fs.readFileSync(".git/HEAD");'],
    ["folder", 'fs.existsSync(".git"); fs.existsSync(".git/HEAD");'],
    ["folder", 'fs.existsSync(".git"); execFileSync("ls", [".git"]);'],
  ] as const)("a look into it does not (%s): %s", (git, body) => {
    const row = rowOf(body, git);
    expect(row?.paths).toContain(".git");
    expect(row).not.toHaveProperty("gitKind");
    expect(row?.gitLook?.heads).toEqual([git === "file" ? "none" : HEAD.trim()]);
  });

  it("a link to it does not, whichever call comes first", () => {
    const row = rowOf('fs.statSync("link"); fs.readFileSync("link");', "file", { link: ".git" });
    expect(row?.paths).toContain(".git");
    expect(row).not.toHaveProperty("gitKind");
  });

  it.each([
    ['fs.readFileSync(".git/HEAD");', {}],
    ['fs.existsSync(".git/config");', { configs: ["none"] }],
    ['fs.existsSync(".git/index");', { unheld: ["existsSync .git/index"] }],
    ['execFileSync("cat", [".git/HEAD"]);', { unheld: ["a command with .git/HEAD"] }],
  ])(
    "a run that names only something below it says what it looked at (032-872): %s",
    (body, said) => {
      const row = rowOf(body, "folder");
      expect(row?.paths).not.toContain(".git");
      expect(row).not.toHaveProperty("gitKind");
      expect(row?.gitLook).toEqual({ looks: row?.gitLook?.looks, heads: [HEAD.trim()], ...said });
    },
  );

  it("a look below it is told also when the run read nothing else (032-872)", () => {
    const root = "/w" as AbsolutePath;
    const recorded = new Map();
    const entry = recordedFile(recorded, "/w/a.test.ts" as AbsolutePath);
    const testFile = { project: "p", path: "a.test.ts" as RelativePath };
    const rows = () => observedInputs(recorded, [testFile], new WorktreePaths(root));
    expect(rows()).toEqual([]);
    entry.used.add("/w/.git" as AbsolutePath);
    entry.looks.add("readFileSync .git/HEAD");
    entry.heads.add("ref: refs/heads/main");
    expect(rows()).toEqual([
      {
        testFile,
        paths: [],
        directories: [],
        gitLook: { looks: ["readFileSync .git/HEAD"], heads: ["ref: refs/heads/main", "none"] },
      },
    ]);
  });

  it("a command that has only `.git` itself as an argument tells nothing of it", () => {
    const row = rowOf('fs.readFileSync("main.mjs"); execFileSync("echo", [".git"]);', "folder");
    expect(row?.paths).toContain("main.mjs");
    expect(row).not.toHaveProperty("gitLook");
  });

  it("names the first three names that it looks at, and each HEAD that stood there", () => {
    const row = rowOf(
      [
        'fs.readFileSync(".git/HEAD");',
        'fs.writeFileSync(".git/HEAD", "ref: refs/heads/next");',
        'fs.readdirSync(".git"); fs.realpathSync(".git"); fs.existsSync(".git/index"); fs.existsSync(".git/x");',
      ].join("\n"),
      "folder",
    );
    expect(row?.gitLook).toEqual({
      looks: ["readFileSync .git/HEAD", "readdirSync .git", "existsSync .git/index"],
      heads: [HEAD.trim(), "ref: refs/heads/next"],
      unheld: ["writeFileSync .git/HEAD", "readdirSync .git", "existsSync .git/index"],
    });
  });

  const REPOSITORY = {
    ".git/HEAD": HEAD,
    ".git/config": "[core]\n",
    ".git/index": "",
    ".git/refs/heads/main": "one\n",
    ".git/refs/heads/side": "two\n",
  };
  const lookOf = (body: string, more: Record<string, string> = {}, link?: string) =>
    observe(
      {
        "main.mjs": `import * as fs from "node:fs";import { execFileSync } from "node:child_process";fs.existsSync(".git");${body}`,
        ...REPOSITORY,
        ...more,
      },
      "main.mjs",
      link === undefined ? {} : { links: { link } },
    ).inputs[0]?.gitLook;
  const CONFIG = createHash("sha1").update(REPOSITORY[".git/config"]).digest("hex");

  it.each([
    ['fs.readFileSync(".git/HEAD");', {}],
    ['fs.realpathSync(".git"); fs.statSync(".git/HEAD");', {}],
    ['fs.readFileSync(".git/config");', { configs: [CONFIG] }],
    ['fs.closeSync(fs.openSync(".git/config", "r"));', { configs: [CONFIG] }],
    ['fs.existsSync(".git/commondir");', { configs: [CONFIG] }],
    ['fs.readFileSync(".git/refs/heads/main");', { commits: ["one"] }],
    ['fs.readFileSync("link");', { configs: [CONFIG] }, ".git/config"],
  ])("a look that a key can hold gives what it said (032-1021): %s", (body, said, link?) => {
    const look = lookOf(body, {}, link);
    expect(look).toEqual({ looks: look?.looks, heads: [HEAD.trim()], ...said });
  });

  it.each([
    ['fs.readdirSync(".git");', "readdirSync .git"],
    ['fs.statSync(".git"); await fs.promises.readdir(".git");', "readdir .git"],
    ['fs.existsSync(".git/packed-refs");', "existsSync .git/packed-refs"],
    ['fs.statSync(".git/refs");', "statSync .git/refs"],
    ['fs.closeSync(fs.openSync(".git/index", "r"));', "openSync .git/index"],
    ['fs.closeSync(fs.openSync(".git/config", "a"));', "openSync .git/config"],
    ['fs.readFileSync(".git/refs/heads/side");', "readFileSync .git/refs/heads/side"],
    ['fs.readFileSync(".git/HEAD"); fs.writeFileSync(".git/HEAD", "");', "writeFileSync .git/HEAD"],
    ['fs.copyFileSync(".git/config", ".git/copy");', "copyFileSync .git/copy"],
    ['fs.cpSync(".git", "copy", { recursive: true });', "cpSync .git"],
    ['execFileSync("ls", [".git"]);', "a command with .git"],
    ['execFileSync("cat", [".git/config"]);', "a command with .git/config"],
    ['fs.existsSync("link/index");', "existsSync .git/index", ".git"],
    ['fs.statSync("link");', "statSync .git", ".git"],
  ])("any other is named as one that none holds (032-1021): %s", (body, unheld, link?) => {
    expect(lookOf(body, {}, link)?.unheld).toContain(unheld);
  });

  it("a repository with more settings than its config says so", () => {
    const more = { ".git/config.worktree": "" };
    const said = lookOf('fs.readFileSync(".git/config");', more);
    expect(said?.configs).toEqual(["other"]);
    expect(said).not.toHaveProperty("unheld");
    expect(lookOf('fs.readFileSync(".git/config.worktree");', more)?.unheld).toEqual([
      "readFileSync .git/config.worktree",
    ]);
  });

  it("settings and a commit that move during the run have two texts", () => {
    const body =
      'fs.readFileSync(".git/config"); fs.readFileSync(".git/refs/heads/main"); execFileSync("sh", ["-c", "echo x > .git/config; echo x > .git/refs/heads/main"]);';
    const said = lookOf(body);
    expect(said?.configs).toEqual([CONFIG, expect.stringMatching(/^[0-9a-f]{40}$/)]);
    expect(said?.commits).toEqual(["one", "x"]);
  });

  it("reads the HEAD that a linked worktree's pointer names", () => {
    const seen = observe({
      "main.mjs": 'import fs from "node:fs"; fs.readFileSync(".git", "utf8");',
      ".git": "gitdir: admin/worktrees/x\n",
      "admin/worktrees/x/HEAD": "ref: refs/heads/side\n",
    });
    expect(seen.inputs[0]?.gitLook).toEqual({
      looks: ["readFileSync .git"],
      heads: ["ref: refs/heads/side"],
    });
  });

  it("a question for its kind has no look", () => {
    expect(rowOf('fs.existsSync(".git");', "folder")).not.toHaveProperty("gitLook");
  });
});
