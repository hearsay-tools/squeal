// PROBE BRANCH ONLY (032-1413): a file that Git ignores makes a test fail in the second worktree only.
// Does Squeal there say "passed", from the result of the first one? node only.mjs <arm> <install> <out.json>
import { execFileSync, spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, rmSync, symlinkSync } from "node:fs";
import { join } from "node:path";
import { Kit } from "../bench/d17/kit.mjs";
import { put } from "../bench/runners/project.mjs";
import { sleep } from "../bench/runners/side.mjs";

const [arm, install, out] = process.argv.slice(2);
const TESTS = 30;
const kit = new Kit({ arm, install, lane: "only", out, total: TESTS });
const { side } = kit;
side.name = arm === "stable" ? "stable" : "beta";
const work = join(kit.first, "..");
const template = join(work, "template");

const HEAD = `import { expect, it } from "vitest";\n`;
const is = (root, code, value) => put(root, "t0.test.mjs", `${HEAD}${code}\nit("works", () => expect(v).toBe(1));\n${value ?? ""}`);
const config = (root, more) =>
  put(
    root,
    "vitest.config.mjs",
    `import { existsSync } from "node:fs";
const at = import.meta.dirname;
const pick = () => at + "/src/" + (existsSync(at + "/made/two") ? "two" : "one") + ".mjs";
export default { ${more} test: { cache: false, include: ["*.test.mjs"] } };\n`,
  );
const picks = (root, more) => {
  config(root, more);
  is(root, `import v from "#pick";`);
};
const link = (root, to) => {
  rmSync(join(root, "node_modules/own"), { force: true });
  symlinkSync(to, join(root, "node_modules/own"));
};
const workspace = (root) => {
  for (const [name, n] of [["own", 1], ["other", 2]]) {
    put(root, `packages/${name}/package.json`, `{"name":"own","main":"dist/index.js"}\n`);
    put(root, `packages/${name}/index.js`, `export default ${n};\n`);
  }
  is(root, `import v from "own";`);
};
const two = (root) => put(root, "made/two", "");

/** What is in both, what is linked in both, and what only the second has. */
const CASES = {
  "a script that a build left beside its source": {
    both: (r) => {
      is(r, `import v from "./src/built";`);
      put(r, "src/built.ts", "export default 1;\n");
    },
    here: (r) => put(r, "src/built.js", "export default 2;\n"),
  },
  "a file of one's own that the code loads if it is there": {
    both: (r) => is(r, `const v = await import("./made/local.mjs").then((m) => m.default, () => 1);`),
    here: (r) => put(r, "made/local.mjs", "export default 2;\n"),
  },
  "a generated file with other content": {
    both: (r) => is(r, `import v from "./made/client.mjs";`),
    ignored: (r) => put(r, "made/client.mjs", "export default 1;\n"),
    here: (r) => put(r, "made/client.mjs", "export default 2;\n"),
  },
  "a folder that is not fetched here": {
    both: (r) => is(r, `const v = await import("./made/module/a.mjs").then((m) => m.default, () => 0);`),
    first: (r) => put(r, "made/module/a.mjs", "export default 1;\n"),
  },
  "a package of the workspace that is built here": {
    both: workspace,
    ignored: (r) => link(r, "../packages/own"),
    here: (r) => put(r, "packages/own/dist/index.js", "export default 2;\n"),
  },
  "a package that is linked to another folder here": {
    both: workspace,
    ignored: (r) => link(r, "../packages/own"),
    here: (r) => link(r, "../packages/other"),
  },
  "a tsconfig that a tool makes": {
    both: (r) => {
      is(r, `import "./src/uses.ts";\nconst v = globalThis.hit ?? 1;`);
      put(r, "src/uses.ts", `import { x } from "./hits.mjs";\nexport const y = 1;\n`);
      put(r, "src/hits.mjs", "globalThis.hit = 2;\nexport const x = 1;\n");
      put(r, "tsconfig.json", `{"extends":"./made/tsconfig.json"}\n`);
    },
    ignored: (r) => put(r, "made/tsconfig.json", "{}\n"),
    here: (r) => put(r, "made/tsconfig.json", `{"compilerOptions":{"verbatimModuleSyntax":true}}\n`),
  },
  "a folder that a glob lists": {
    both: (r) => is(r, `const v = 1 + Object.keys(import.meta.glob("./made/*.mjs")).length;`),
    here: (r) => put(r, "made/one.mjs", "export default 1;\n"),
  },
  "an .env.local of one's own": {
    both: (r) => is(r, `const v = Number(import.meta.env.VITE_PICK ?? 1);`),
    here: (r) => put(r, ".env.local", "VITE_PICK=2\n"),
  },
  "an alias that the configuration takes from an ignored file": {
    both: (r) => picks(r, `resolve: { alias: { "#pick": pick() } },`),
    here: two,
  },
  "a plugin that leads an import by an ignored file": {
    both: (r) => picks(r, `plugins: [{ name: "mine", resolveId: (id) => (id === "#pick" ? pick() : null) }],`),
    here: two,
  },
  "a plugin that reads the path of the worktree": {
    both: (r) =>
      picks(
        r,
        `plugins: [{ name: "mine", resolveId: (id) => (id === "#pick" ? at + "/src/" + (at.endsWith("/two") ? "two" : "one") + ".mjs" : null) }],`,
      ),
  },
  "a plugin that changes how another one leads an import": {
    both: (r) => {
      config(
        r,
        `plugins: [{ name: "mine", configResolved(c) {
  const alias = c.plugins.find((p) => p.name === "alias"), old = alias.resolveId;
  const next = old?.handler ?? old;
  alias.resolveId = async function (id, ...rest) {
    return id === "./src/pick.mjs" ? pick() : next?.call(this, id, ...rest);
  };
} }],`,
      );
      put(r, "src/pick.mjs", "export default 1;\n");
      is(r, `import v from "./src/pick.mjs";`);
    },
    here: two,
  },
};

function files(root, each) {
  put(root, ".gitignore", "node_modules/\nmade/\ndist/\nsrc/built.js\n.env.local\n");
  put(root, "package.json", `{"type":"module","private":true,"devDependencies":{"vitest":"5.0.3"}}\n`);
  put(root, "squeal.config.json", `{"baseline":{"onStart":"lookup-then-run-missing"}}\n`);
  put(root, "src/one.mjs", "export default 1;\n");
  put(root, "src/two.mjs", "export default 2;\n");
  config(root, "");
  for (let n = 1; n < TESTS; n++)
    put(root, `t${n}.test.mjs`, `${HEAD}import v from "./src/one.mjs";\nit("works", () => expect(v).toBe(1));\n`);
  each.both(root);
}
const packages = (cwd) =>
  execFileSync("pnpm", ["install", "--frozen-lockfile", "--ignore-workspace"], { cwd, stdio: "ignore" });
const real = (cwd) => {
  const run = spawnSync(process.execPath, ["node_modules/vitest/vitest.mjs", "run", "t0.test.mjs"], { cwd, encoding: "utf8" });
  return run.status === 0 ? "passes" : "fails";
};

/** Twice at rest, five seconds apart: a walk can be found wrong after the first answer. */
async function settled(cwd) {
  await kit.quiet(cwd, 120_000);
  await sleep(5000);
  await kit.quiet(cwd, 120_000);
  return side.counts(cwd);
}

await kit.measure(async () => {
  mkdirSync(template, { recursive: true });
  files(template, { both: () => {} });
  execFileSync("pnpm", ["install", "--ignore-workspace"], { cwd: template, stdio: "ignore" });
  for (const [what, each] of Object.entries(CASES)) {
    const home = join(work, `case${Object.keys(CASES).indexOf(what)}`);
    const [one, other] = [join(home, "one"), join(home, "two")];
    mkdirSync(one, { recursive: true });
    files(one, each);
    cpSync(join(template, "pnpm-lock.yaml"), join(one, "pnpm-lock.yaml"));
    kit.git(one, "init", "-qb", "main");
    kit.git(one, "add", "-A");
    kit.git(one, "commit", "-qm", "project");
    packages(one);
    each.ignored?.(one);
    each.first?.(one);
    await side.start(one);
    await side.squeal(["start"], { cwd: one });
    const there = await settled(one);

    kit.git(one, "worktree", "add", "-qb", "two", other);
    packages(other);
    each.ignored?.(other);
    each.here?.(other);
    await side.start(other);
    await side.squeal(["start"], { cwd: other });
    const here = await settled(other);
    const truth = [real(one), real(other)];
    const said = here?.failing === 1 ? "fails" : here?.passing === TESTS ? "PASSES" : JSON.stringify(here);
    const right = truth[0] === "passes" && truth[1] === "fails" && there?.passing === TESTS;
    console.log(`CASE ${arm} | ${what} | really ${truth.join(", ")}${right ? "" : ` (NO CASE ${JSON.stringify(there)})`} | said here: ${said}`);
    kit.record.answers.push({ what, truth, there, here, said });
    kit.save();
    for (const cwd of [other, one]) await side.squeal(["stop"], { cwd });
    if (existsSync(join(one, ".git/squeal/logs")))
      cpSync(join(one, ".git/squeal/logs"), `${out}.logs/${home.split("/").pop()}`, { recursive: true });
  }
});
if (!kit.record.finished) process.exitCode = 1;
