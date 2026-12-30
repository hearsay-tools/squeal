import { describe, expect, it } from "vitest";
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

  it("a run that names only something below it reports nothing of it", () => {
    const row = rowOf('fs.readFileSync(".git/HEAD");', "folder");
    expect(row?.paths).not.toContain(".git");
    expect(row).not.toHaveProperty("gitKind");
    expect(row?.gitLook).toEqual({ looks: ["readFileSync .git/HEAD"], heads: [HEAD.trim()] });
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
    });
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
