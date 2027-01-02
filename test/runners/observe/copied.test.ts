import { describe, expect, it } from "vitest";
import { observe } from "./helpers.js";

/*
 * 032-1424. `cp` of a folder brings each name and each byte in it, and Node asks for them below
 * `fs`. The row has to have them, or a pass stays when one of them changes.
 */
const FILES = {
  "data/value": "1",
  "data/sub/deep": "1",
  "data/node_modules/p/index.js": "",
  "other/o": "1",
  "src/a": "1",
};
const LINKS = {
  "data/file": "../src/a",
  "data/folder": "../other",
  "data/none": "gone",
  to: "data",
};
const run = (body: string, files: Record<string, string> = FILES) => {
  const { inputs } = observe(
    {
      "main.mjs": `import fs from "node:fs"; import { rmSync } from "node:fs"; import { tmpdir } from "node:os"; ${body}`,
      ...files,
    },
    "main.mjs",
    { links: LINKS },
  );
  const { paths = [], directories = [], absent = [], rewritten = [], ...rest } = inputs[0] ?? {};
  return { paths, directories, absent, rewritten, gitKind: rest.gitKind, gitLook: rest.gitLook };
};
const IN = ["data/file", "data/none", "data/sub/deep", "data/value"];

describe("observedInputs: a folder that the test copies", { timeout: 60_000 }, () => {
  it.each([
    'fs.cpSync("data", "out", { recursive: true });',
    'await fs.promises.cp("data", "out", { recursive: true });',
    'await new Promise((r) => fs.cp("data", "out", { recursive: true }, r));',
    'fs.cpSync(Buffer.from("data"), "out", { recursive: true });',
    'fs.cpSync("data", "out", { recursive: true }); fs.rmSync("out", { recursive: true });',
  ])("has each name and each file in it: %s", (body) => {
    const { paths, directories } = run(body);
    // Node 22 asks for more by `fs` itself: each name in `out`, and a link there by what it leads to.
    expect(paths).toEqual(expect.arrayContaining(IN));
    expect(paths.filter((path) => /node_modules|^other/.test(path))).toEqual([]);
    expect(directories).toEqual(expect.arrayContaining(["data", "data/sub"]));
    expect(directories).not.toContain("other");
  });

  it("by the name of a link and by its own", () => {
    const { paths, directories } = run('fs.cpSync("to/", "out", { recursive: true });');
    expect(paths).toEqual(
      expect.arrayContaining(["data/sub/deep", "data/value", "src/a", "to/file", "to/value"]),
    );
    expect(directories).toEqual(expect.arrayContaining(["data", "data/sub", "to", "to/sub"]));
  });

  it("and what a link in it leads to, if the copy follows that", () => {
    const { paths, directories } = run(
      'try { fs.cpSync("data", "out", { recursive: true, dereference: true }); } catch {}',
    );
    expect(paths).toEqual(expect.arrayContaining([...IN, "data/folder/o", "other/o"]));
    expect(directories).toEqual(expect.arrayContaining(["data/folder", "other"]));
  });

  const LEFT_OUT = "filter: (from) => !/(^|[/]|\\\\)(sub|out|folder|\\.git)$/.test(from)";
  it.each([
    `fs.cpSync(".", to, { recursive: true, ${LEFT_OUT} });`,
    `await fs.promises.cp(".", to, { recursive: true, ${LEFT_OUT} });`,
    `await new Promise((r) => fs.cp(".", to, { recursive: true, ${LEFT_OUT} }, r));`,
  ])("has what a filter lets pass, and of the rest only the names: %s", (body) => {
    const { paths, directories, gitKind, gitLook } = run(
      `const to = fs.mkdtempSync(tmpdir() + "/copy-"); ${body} rmSync(to, { recursive: true });`,
      {
        ...FILES,
        ".git/HEAD": "ref: refs/heads/main\n",
      },
    );
    expect(paths).toEqual(expect.arrayContaining(["data/value", "other/o", "src/a"]));
    expect(paths).not.toContain("data/sub/deep");
    expect(directories).toEqual(expect.arrayContaining(["", "data", "other", "src"]));
    expect(directories).not.toContain("data/sub");
    expect([gitKind, gitLook]).toEqual([undefined, undefined]);
  });

  it.each(["", "folder", "file"])("the same if the copy also follows links: %s", (out) => {
    const { paths, directories } = run(
      `fs.cpSync("data", "out", { recursive: true, dereference: true, filter: (from) => !/(none|node_modules|${out || "-"})$/.test(from) });`,
    );
    const through = (path: string, isIn: boolean) => expect(paths.includes(path), path).toBe(isIn);
    through("data/sub/deep", true);
    through("data/folder/o", out !== "folder");
    through("other/o", out !== "folder");
    through("src/a", out !== "file");
    expect(directories.includes("other")).toBe(out !== "folder");
  });

  it("and ends in a circle of links", () => {
    const { paths } = run(
      'fs.symlinkSync("..", "data/sub/up"); try { fs.cpSync("data", "out", { recursive: true, dereference: true }); } catch {}',
    );
    expect(paths).toEqual(expect.arrayContaining(["data/value", "data/sub/deep"]));
  });

  it("not what the run made itself", () => {
    const { paths, rewritten } = run(
      'fs.mkdirSync("made"); fs.writeFileSync("made/f", "1"); fs.cpSync("made", "out", { recursive: true }); fs.rmSync("made", { recursive: true }); fs.rmSync("out", { recursive: true });',
    );
    expect(paths).toEqual(["main.mjs"]);
    expect(rewritten).not.toContain("made/f");
  });

  it.each([
    'fs.renameSync("data", "moved"); fs.readdirSync("moved"); fs.renameSync("moved", "data");',
    'await fs.promises.rename("data", "moved"); await fs.promises.rename("moved", "data");',
    'await new Promise((r) => fs.rename("data", "moved", r)); fs.renameSync("moved", "data");',
  ])("has each file in a folder that moves, which it also wrote: %s", (body) => {
    const { paths, rewritten } = run(body);
    expect(paths).toEqual(expect.arrayContaining(["data/sub/deep", "data/value"]));
    expect(rewritten).toContain("data");
  });

  it("not what the run wrote before it moved that", () => {
    const { paths, rewritten } = run(
      'fs.writeFileSync("new.tmp", "1"); fs.renameSync("new.tmp", "new"); fs.rmSync("new");',
    );
    expect(paths).not.toContain("new.tmp");
    expect(rewritten).not.toContain("new.tmp");
  });

  it("has a file that the test opens as a blob", () => {
    expect(run('await fs.openAsBlob("src/a");').paths).toContain("src/a");
  });
});
