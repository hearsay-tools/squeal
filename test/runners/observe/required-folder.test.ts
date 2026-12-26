import { describe, expect, it } from "vitest";
import { observe } from "./helpers.js";

/*
 * Row 032-886: which file `require("./box")` loads is for `box/package.json` to
 * say, and Node reads it, or finds none, without a call the recorder hears. A
 * `box.js` beside the folder would be loaded in its place.
 */
const BOX = { "src/box/index.js": "", "src/box/other.js": "", "src/plain.js": "" };

describe("observe recorder: a required folder (row 032-886)", { timeout: 60_000 }, () => {
  it("is a read of its package.json and of what would come first, there or not", () => {
    const seen = observe(
      {
        ...BOX,
        "src/full/package.json": '{"main":"lib/entry"}',
        "src/full/lib/entry.js": "",
        "src/up/index.js": "",
        "src/up/in/ask.js": 'require("..");',
        "main.cjs": [
          'const name = ["./src", "box"].join("/");',
          "require(name);",
          'require(require("node:path").join(__dirname, "src/full"));',
          'require("./src/up/in/ask");',
        ].join("\n"),
      },
      "main.cjs",
    );
    expect(seen.paths).toEqual([
      "main.cjs",
      ...["src/box.js", "src/box.json", "src/box.node"],
      "src/box/index.js",
      "src/box/package.json",
      ...["src/full.js", "src/full.json", "src/full.node"],
      "src/full/lib/entry.js",
      "src/full/package.json",
      "src/up/in/ask.js",
      "src/up/index.js",
      "src/up/package.json",
    ]);
  });

  it("is one through a link too", () => {
    const seen = observe({ ...BOX, "main.cjs": 'require("./link");' }, "main.cjs", {
      links: { link: "src/box" },
    });
    expect(seen.paths).toContain("link/package.json");
    expect(seen.paths).toContain("src/box/index.js");
  });

  it("is no read for a required file", () => {
    const seen = observe(
      {
        ...BOX,
        "src/a b.js": "",
        "main.cjs":
          'require("./src/plain"); require("./src/box/other.js"); require("./src/a b"); require(require("node:url").pathToFileURL(__dirname + "/src/plain.js").pathname);',
      },
      "main.cjs",
    );
    expect(seen.paths).toEqual(["main.cjs", "src/a b.js", "src/box/other.js", "src/plain.js"]);
  });

  it("is one where the folder and its file share a name", () => {
    const seen = observe(
      {
        "src/box/box.js": "",
        "src/box/package.json": '{"main":"box.js"}',
        "main.cjs": 'require("./src/box");',
      },
      "main.cjs",
    );
    expect(seen.paths).toContain("src/box/package.json");
  });
});
