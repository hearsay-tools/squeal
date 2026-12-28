import { mkdirSync, writeFileSync, symlinkSync, rmSync, mkdtempSync, realpathSync } from "node:fs";
import { dirname, join } from "node:path";
import { tmpdir } from "node:os";
import { pathToFileURL } from "node:url";
const H = process.env.H!;
const im = (p: string) => import(pathToFileURL(join(H, p)).href);
const { VitestAdapter } = await im("src/runners/vitest/adapter.ts");
const { WorktreePaths } = await im("src/core/fs/worktree-paths.ts");
const { loadVitest } = await im("src/runners/vitest/load.ts");
const NM = process.env.NM ?? "node_modules";
type Files = Record<string, string>;
const T = (b: string) => `import { it, expect } from "vitest";\n${b}\nit("t", () => {});\n`;
const CFG = `export default { test: { include: ["t/**/*.test.ts"] } };`;
const base = (f: Files): Files => ({ "package.json": '{"type":"module","private":true}', "vitest.config.mjs": CFG, "tsconfig.json": "{}", ...f });
export const CASES: Record<string, [Files, Files]> = {
  castGlob: [{ "t/a.test.ts": T('const m = (import.meta as any).glob("./x/*.ts", { eager: true });'), "t/x/one.ts": "export default 1" }, { "t/x/two.ts": "export default 2" }],
  commentImport: [{ "t/a.test.ts": T('export const f = (l: string) => import(/* webpackChunkName: "x" */ `./x/${l}.ts`);'), "t/x/one.ts": "export default 1" }, { "t/x/two.ts": "export default 2" }],
  castImport: [{ "t/a.test.ts": T('export const f = (l: string) => import((`./x/${l}.ts`));'), "t/x/one.ts": "export default 1" }, { "t/x/two.ts": "export default 2" }],
  optGlob: [{ "t/a.test.ts": T('const m = import.meta\n  .glob("./x/*.ts", { eager: true });'), "t/x/one.ts": "export default 1" }, { "t/x/two.ts": "export default 2" }],
  aliasImport: [{ "vitest.config.mjs": `import {resolve} from "node:path"; export default { resolve: { alias: { "@": resolve(import.meta.dirname, "src") } }, test: { include: ["t/**/*.test.ts"] } };`, "t/a.test.ts": T('export const f = (l: string) => import(`@/x/${l}.ts`);'), "src/x/one.ts": "export default 1" }, { "src/x/two.ts": "export default 2" }],
  refs: [{ "tsconfig.json": '{"files":[],"references":[{"path":"./config/app.json"}]}', "config/app.json": '{"compilerOptions":{},"include":["../t","../src"]}', "t/a.test.ts": T('import { Foo } from "../src/foo";'), "src/foo.ts": "export class Foo {}" }, { "config/app.json": '{"compilerOptions":{"verbatimModuleSyntax":true},"include":["../t","../src"]}' }],
  refsUp: [{ "tsconfig.json": '{"files":[],"references":[{"path":"./config/app.json"}]}', "config/app.json": '{"compilerOptions":{"composite":true},"include":["../t","../src"]}', "t/a.test.ts": T('import { Foo } from "../src/foo";'), "src/foo.ts": "export class Foo {}" }, { "config/app.json": '{"compilerOptions":{"composite":true,"verbatimModuleSyntax":true},"include":["../t","../src"]}' }],
  verb: [{ "t/a.test.ts": T('import { Foo } from "../src/foo";'), "src/foo.ts": "export class Foo {}" }, { "tsconfig.json": '{"compilerOptions":{"verbatimModuleSyntax":true}}' }],
  mocks: [{ "t/a.test.ts": 'import { it, vi } from "vitest"; import { a } from "../src/foo"; vi.mock("../src/foo"); it("t",()=>{a()});', "src/foo.ts": "export const a = () => 1" }, { "src/__mocks__/foo.ts": "export const a = () => 2" }],
  css: [{ "vitest.config.mjs": `export default { test: { css: true, include: ["t/**/*.test.ts"] } };`, "t/a.test.ts": T('import "../src/a.css";'), "src/a.css": '@import "./b.css"; a{color:red}', "src/b.css": "b{color:red}" }, { "src/b.css": '@import "./c.css";', "src/c.css": "c{color:red}" }],
  cssModule: [{ "t/a.test.ts": T('import s from "../src/a.module.css"; export {s};'), "src/a.module.css": '.a{composes: b from "./b.module.css"}', "src/b.module.css": ".b{color:red}" }, { "src/b.module.css": ".b{color:blue}" }],
  json: [{ "t/a.test.ts": T('import s from "../src/a.json"; export {s};'), "src/a.json": '{}' }, {}],
  raw: [{ "t/a.test.ts": T('import s from "../src/a.txt?raw"; export {s};'), "src/a.txt": 'x' }, {}],
  worker: [{ "t/a.test.ts": T('import W from "../src/w?worker"; export {W};'), "src/w.ts": 'import "./dep"; export {}', "src/dep.ts": "export {}" }, {}],
  dynNoExt: [{ "t/a.test.ts": T('export const f = (l: string) => import(`./x/${l}`);'), "t/x/one.ts": "export default 1" }, { "t/x/two.ts": "export default 2" }],
};
Object.assign(CASES, {
  tpl2: [{ "t/a.test.ts": T('export const f = (l: string) => import(`./x/` + l + `.ts`);'), "t/x/one.ts": "export default 1" }, { "t/x/two.ts": "export default 2" }],
  tplComment2: [{ "t/a.test.ts": T('export const f = (l: string) => import(\n  /* c */\n  `./x/${l}.ts`\n);'), "t/x/one.ts": "export default 1" }, { "t/x/two.ts": "export default 2" }],
  bangGlob: [{ "t/a.test.ts": T('const m = import.meta.glob!("./x/*.ts", { eager: true });'), "t/x/one.ts": "export default 1" }, { "t/x/two.ts": "export default 2" }],
  tsIgnoreGlob: [{ "t/a.test.ts": T('// @ts-ignore\nconst m = (import.meta).glob("./x/*.ts", { eager: true });'), "t/x/one.ts": "export default 1" }, { "t/x/two.ts": "export default 2" }],
  lazyCastGlob: [{ "t/a.test.ts": T('const m = (import.meta as unknown as { glob(p: string): Record<string, () => Promise<unknown>> }).glob("./x/*.ts");'), "t/x/one.ts": "export default 1" }, { "t/x/two.ts": "export default 2" }],
  jsComment: [{ "t/a.test.ts": T('import { f } from "../src/l.js"; export { f };'), "src/l.js": 'export const f = (l) => import(/* webpackChunkName: "l" */ `./x/${l}.js`);', "src/x/one.js": "export default 1" }, { "src/x/two.js": "export default 2" }],
  refExtends: [{ "tsconfig.json": '{"files":[],"references":[{"path":"./config/app.json"}]}', "config/app.json": '{"extends":"./shared.json","include":["../t","../src"]}', "config/shared.json": "{}", "t/a.test.ts": T('import { Foo } from "../src/foo";'), "src/foo.ts": "export class Foo {}" }, { "config/shared.json": '{"compilerOptions":{"verbatimModuleSyntax":true}}' }],
  jsxSource: [{ "t/a.test.ts": T('import a from "../src/c"; export {a};'), "src/c.tsx": "export default () => <a/>;", "tsconfig.json": '{"compilerOptions":{"jsx":"react-jsx","jsxImportSource":"#jsx"}}', "package.json": '{"type":"module","imports":{"#jsx/*":"./jsx/*.ts"}}', "jsx/jsx-runtime.ts": "export const jsx=1,jsxs=1,Fragment=1", "jsx/jsx-dev-runtime.ts": "export const jsxDEV=1,Fragment=1" }, { "jsx/jsx-dev-runtime.js": "export const jsxDEV=1,Fragment=1" }],
});
async function walk(files: Files) {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "w-")));
  try {
    for (const [p, t] of Object.entries(files)) { mkdirSync(dirname(join(root, p)), { recursive: true }); writeFileSync(join(root, p), t); }
    symlinkSync(NM, join(root, "node_modules"));
    const paths = new WorktreePaths(root as never);
    const a = new VitestAdapter(paths, await loadVitest(root as never));
    try {
      const envs = await a.environment();
      const list = await a.testFiles();
      const out: any = {};
      for (const f of list) { const c = await a.closure(f); out[f.path] = { own: c.ownWalk ?? false, globs: c.globs, paths: c.paths, packages: c.packages.imports.map((i: any) => i.name) }; }
      return { walks: envs.map((e: any) => e.walks), envFiles: envs.map((e: any) => e.files), out };
    } finally { await a.close(); }
  } finally { rmSync(root, { recursive: true, force: true }); }
}
const only = process.argv.slice(2);
for (const [name, [a, d]] of Object.entries(CASES)) {
  if (only.length && !only.includes(name)) continue;
  try {
    const A = await walk(base(a)), B = await walk({ ...base(a), ...d });
    const same = JSON.stringify(A.out) === JSON.stringify(B.out);
    const setSame = JSON.stringify(A.walks) === JSON.stringify(B.walks) && JSON.stringify(A.envFiles) === JSON.stringify(B.envFiles);
    console.log(`== ${name}: walks ${same ? "same" : "DIFFER"}; settings ${setSame ? "same" : "differ"}; shared=${A.walks[0] !== undefined}`);
    for (const [k, v] of Object.entries<any>(A.out)) console.log("  A", k, "own", v.own, JSON.stringify(v.paths));
    if (!same) for (const [k, v] of Object.entries<any>(B.out)) console.log("  B", k, "own", v.own, JSON.stringify(v.paths));
  } catch (e) { console.log(`== ${name}: ERROR`, (e as Error).stack?.slice(0, 600)); }
}
process.exit(0);
