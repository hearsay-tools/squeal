import { mkdirSync, realpathSync, symlinkSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { createVitestAdapter } from "../../../src/runners/vitest/index.js";
import { openFixture, ref, SLOW } from "./helpers.js";

/*
 * Row 032-883: `/a.txt` names `public/a.txt` when the root has no such file.
 * The closure named the root's only, so an edit, a delete or a new file under
 * `public` kept every result, also after a restart.
 */
const TEST = ref("t.test.ts");
const TWIN = /^(public|static)\//;

interface Case {
  readonly specifier: string;
  readonly dir?: string;
}
const CASES: Record<string, Case> = {
  "a raw text": { specifier: "/a.txt?raw" },
  "a raw text in a folder of the config's": { specifier: "/in/a.txt?raw", dir: "static" },
  "an inlined picture": { specifier: "/a.svg?inline" },
};

const files = ({ specifier, dir }: Case) => ({
  "vitest.config.ts": `export default {
    ${dir === undefined ? "" : `publicDir: "${dir}",`}
    test: { include: ["*.test.ts"] },
  };`,
  "t.test.ts": `import { expect, it } from "vitest";
it("reads", async () => {
  const text = await import("${specifier}").then((m) => decodeURIComponent(m.default), () => "none");
  expect(/old|new|none/.exec(text)?.[0]).toBe("old");
});`,
  "plain.test.ts": 'import { it } from "vitest"; it("t", () => {});',
});
const text = (value: string) => `<svg xmlns="http://www.w3.org/2000/svg"><!--${value}--></svg>`;

describe.each(["vitest", "vitest-4.1"])(
  "%s: a file of the public folder (032-883)",
  SLOW,
  (install) => {
    const open = (files: Record<string, string>) =>
      openFixture("basic", files, (root) => {
        const installed = realpathSync(join(import.meta.dirname, "../../../node_modules", install));
        mkdirSync(join(root, "node_modules"), { recursive: true });
        symlinkSync(installed, join(root, "node_modules/vitest"));
        return createVitestAdapter({ root });
      });

    it.each(Object.entries(CASES))("%s: new, edited and deleted", async (_, c) => {
      const path = `${c.dir ?? "public"}${c.specifier.replace(/\?.*/, "")}`;
      const fx = await open(files(c));
      const outcome = async () =>
        (await fx.adapter.run([TEST], fx.runOptions())).results.map((r) => r.outcome);
      const walk = async (test = TEST) => (await fx.adapter.closure(test)).paths;
      const steps = [
        ["add", "old", "pass"],
        ["change", "new", "fail"],
        ["change", "old", "pass"],
        ["delete", "", "fail"],
      ] as const;
      expect.soft(await outcome()).toEqual(["fail"]);
      expect.soft(await walk()).toContain(path);
      for (const [kind, value, expected] of [...steps, ...steps]) {
        if (kind === "delete") fx.remove(path);
        else fx.write(path, text(value));
        await fx.adapter.invalidate([{ path, kind }]);
        const { direct } = await fx.adapter.affected([path]);
        expect.soft(direct, `${kind} ${value}`).toEqual([TEST]);
        expect.soft(await walk(), `${kind} ${value}`).toContain(path);
        expect.soft(await outcome(), `${kind} ${value}`).toEqual([expected]);
      }
      expect((await walk(ref("plain.test.ts"))).filter((p) => TWIN.test(p))).toEqual([]);
    });

    it("gives its URL to a file of the root, and takes it back", async () => {
      const fx = await open(files({ specifier: "/a.txt?raw" }));
      const outcome = async () =>
        (await fx.adapter.run([TEST], fx.runOptions())).results.map((r) => r.outcome);
      const step = async (path: string, value: string | null) => {
        if (value === null) fx.remove(path);
        else fx.write(path, text(value));
        await fx.adapter.invalidate([{ path, kind: value === null ? "delete" : "add" }]);
        const { paths } = await fx.adapter.closure(TEST);
        return [await outcome(), paths.includes(path)];
      };
      expect(await outcome()).toEqual(["fail"]);
      expect.soft(await step("public/a.txt", "old")).toEqual([["pass"], true]);
      expect.soft(await step("public/a.txt", null)).toEqual([["fail"], true]);
      expect.soft(await step("a.txt", "old"), "root new").toEqual([["pass"], true]);
      expect.soft(await step("a.txt", null), "root gone").toEqual([["fail"], true]);
      expect.soft(await step("public/a.txt", "old"), "public again").toEqual([["pass"], true]);
      expect.soft(await step("a.txt", "new"), "root over public").toEqual([["fail"], true]);
      expect.soft(await step("a.txt", null), "public left").toEqual([["pass"], true]);
      expect.soft(await step("a.txt", "old"), "both").toEqual([["pass"], true]);
      expect.soft((await step("public/a.txt", null))[0], "root left").toEqual(["pass"]);
    });

    it("is one behind a virtual module", async () => {
      const fx = await open({
        ...files({ specifier: "" }),
        "vitest.config.ts": `export default {
        test: { include: ["*.test.ts"] },
        plugins: [{ name: "own", resolveId: (id) => (id === "virtual:hub" ? "\\0" + id : undefined),
          load: (id) => (id === "\\0virtual:hub" ? 'export { default } from "/a.txt?raw";' : undefined) }],
      };`,
        "t.test.ts": `import { expect, it } from "vitest"; import text from "virtual:hub";
        it("reads", () => expect(text).toBe("old"));`,
        "public/a.txt": "old",
      });
      const outcome = async () =>
        (await fx.adapter.run([TEST], fx.runOptions())).results.map((r) => r.outcome);
      expect(await outcome()).toEqual(["pass"]);
      expect((await fx.adapter.closure(TEST)).paths).toContain("public/a.txt");
      fx.write("public/a.txt", "new");
      await fx.adapter.invalidate([{ path: "public/a.txt", kind: "change" }]);
      expect(await outcome()).toEqual(["fail"]);
    });

    it("is no input beside a file of that name in the root", async () => {
      const fx = await open({
        ...files({ specifier: "/a.txt?raw" }),
        "a.txt": text("old"),
        "public/a.txt": text("new"),
      });
      const report = await fx.adapter.run([TEST], fx.runOptions());
      expect(report.results.map((r) => r.outcome)).toEqual(["pass"]);
      const { paths } = await fx.adapter.closure(TEST);
      expect(paths).toContain("a.txt");
      expect(paths.filter((p) => TWIN.test(p))).toEqual([]);
    });
  },
);
