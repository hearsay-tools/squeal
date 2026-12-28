// Throwaway (032-1082, gate of option B): random small projects, one random change each.
// Is a walk stored in one worktree true in another one whose fingerprint is equal?
// node gen.ts <adapter.mjs> <projects folder, vitest installed above it> <first seed> <bases> <out.jsonl> [changes per base]
import { createHash } from "node:crypto";
import { appendFileSync, cpSync, existsSync, lstatSync, mkdirSync, readdirSync, readFileSync, readlinkSync, realpathSync, renameSync, rmSync, statSync, symlinkSync, writeFileSync } from "node:fs";
import { basename, dirname, extname, join, relative } from "node:path";

const [adapterFile, area, first, bases, OUT, per = "4", focus = ""] = process.argv.slice(2) as string[];
const { createVitestAdapter } = await import(adapterFile!);
const TEST = "test/p.test.ts";
const W = (s: string) => `export const which = "${s}";\n`;
function random(seed: number) { let a = seed | 0; return () => { a = (a + 0x6d2b79f5) | 0; let t = Math.imul(a ^ (a >>> 15), 1 | a); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; }; }
const EXTS = [".ts", ".js", ".mjs", ".mts", ".tsx", ".jsx", ".json", ".cjs", "", ".web.ts", ".css", ".d.ts"];
const CODE = [".ts", ".js", ".mjs", ".mts", ".tsx", ".jsx"];
class Tree {
  root: string;
  constructor(root: string) { this.root = root; }
  at(p: string) { return join(this.root, p); }
  has(p: string) { try { lstatSync(this.at(p)); return true; } catch { return false; } }
  write(p: string, t: string) { mkdirSync(dirname(this.at(p)), { recursive: true }); writeFileSync(this.at(p), t); }
  /** Only where nothing is yet: pieces may share names. */
  give(p: string, t: string) { if (!this.has(p)) this.write(p, t); }
  link(to: string, p: string) { mkdirSync(dirname(this.at(p)), { recursive: true }); rmSync(this.at(p), { recursive: true, force: true }); symlinkSync(relative(dirname(p), to) || ".", this.at(p)); }
  all(dir = ""): { p: string; link: boolean; dir: boolean }[] { return names(this.at(dir)).flatMap((e) => { const p = dir ? `${dir}/${e.name}` : e.name; const one = { p, link: e.isSymbolicLink(), dir: e.isDirectory() }; return one.dir ? [one, ...this.all(p)] : [one]; }); }
}
interface Config { alias: string[]; resolve: string[]; plugins: string[]; test: string[]; head: string[] }
interface Build { t: Tree; r: () => number; pick<T>(l: readonly T[]): T; cfg: Config; imports: string[]; walked: string[]; targets: string[]; manifest: Record<string, unknown> }
const body = (ext: string, s: string) => (ext === ".json" ? `{"which":"${s}"}\n` : W(s));
const NAMES = ["x", "y", "lib", "util"];
/** Each piece adds files and one import of the test, sometimes a setting. */
const pieces: Record<string, (b: Build, i: number) => void> = {
  bare: (b) => { const n = b.pick(NAMES); b.t.give(`src/${n}${b.pick(CODE)}`, W("a")); b.imports.push(`../src/${n}`); },
  jsNamesTs: (b) => { const n = b.pick(NAMES); b.t.give(`src/${n}.ts`, W("a")); b.imports.push(`../src/${n}.js`); },
  index: (b) => { const n = b.pick(NAMES); b.t.give(`src/${n}/index${b.pick(CODE)}`, W("a")); b.imports.push(`../src/${n}`); },
  folderMain: (b) => { const n = b.pick(NAMES); b.t.give(`src/${n}/package.json`, `{"main":"./${b.pick(["in/a", "in/a.ts", "./in"])}"}`); b.t.give(`src/${n}/in/a.ts`, W("a")); b.t.give(`src/${n}/in/index.ts`, W("a")); b.imports.push(`../src/${n}`); },
  json: (b) => { const n = b.pick(NAMES); b.t.give(`src/${n}.json`, '{"which":"json"}'); b.imports.push(b.pick([`../src/${n}`, `../src/${n}.json`])); },
  deep: (b, i) => { const n = b.pick(NAMES); b.t.give(`src/d${i}.ts`, `export * from "./${n}/deep";\n`); b.t.give(`src/${n}/deep.ts`, `import "../${b.pick(NAMES)}";\n${W("d")}`); b.imports.push(`../src/d${i}`); },
  gone: (b, i) => { b.t.give(`src/g${i}.ts`, `import("${b.pick(["./gone", "./gone.js", "/gone.js", "gone", "@s/gone", "./gone/index", "/gone.svg"])}").catch(() => 0);\n${W("g")}`); b.imports.push(`../src/g${i}`); },
  aliasFolder: (b) => { const n = b.pick(NAMES); b.cfg.alias.push('{ find: "@", replacement: join(d, "src") }'); b.t.give(`src/${n}${b.pick(CODE)}`, W("a")); b.imports.push(`@/${n}`); },
  aliasOne: (b, i) => { const f = b.pick(["src/plugin/index.ts", "packages/lib/a.ts", "src/x.ts"]); b.cfg.alias.push(`{ find: /^one${i}$/, replacement: join(d, "${f}") }`); b.targets.push(f); b.t.give(f, W("a")); b.imports.push(`one${i}`); },
  aliasOneString: (b, i) => { const f = b.pick(["src/plugin/index.ts", "src/x.ts"]); b.cfg.alias.push(`{ find: "str${i}", replacement: join(d, "${f}") }`); b.targets.push(f); b.t.give(f, W("a")); b.imports.push(`str${i}`); },
  aliasGroup: (b, i) => { b.cfg.alias.push(`{ find: /^grp${i}-([a-z]+)$/, replacement: join(d, "packages/$1/src/index.ts") }`); b.t.give("packages/lib/src/index.ts", W("a")); b.imports.push(`grp${i}-lib`); },
  aliasGroupTsx: (b, i) => { b.cfg.alias.push(`{ find: /^@own\\/plug${i}-([a-z0-9-]+)\\/screen$/, replacement: join(d, "plugins/$1/src/screen/index.tsx") }`); b.t.give("plugins/rep/src/screen/index.tsx", `export * from "./part";\n`); b.t.give("plugins/rep/src/screen/part.ts", W("a")); b.t.give("plugins/two/src/screen/index.tsx", W("two")); b.t.give(`src/pl${i}.ts`, `import "@own/plug${i}-rep/screen";\n${W("a")}`); b.imports.push(b.pick([`@own/plug${i}-rep/screen`, `../src/pl${i}`])); },
  aliasFolderDeep: (b) => { const n = b.pick(NAMES); b.cfg.alias.push('{ find: "@", replacement: join(d, "src") }'); b.t.give(`src/part/${n}${b.pick([".ts", ".tsx", "/index.ts", "/index.tsx"])}`, `import "@/${b.pick(NAMES)}";\n${W("a")}`); for (const m of NAMES) b.t.give(`src/${m}.ts`, W("a")); b.imports.push(`@/part/${n}`); },
  aliasGroupGone: (b, i) => { b.cfg.alias.push(`{ find: /^gone${i}-([a-z]+)$/, replacement: join(d, "packages/$1/src/index.ts") }`); b.t.give(`src/ag${i}.ts`, `import("gone${i}-nope").catch(() => 0);\n${W("g")}`); b.imports.push(`../src/ag${i}`); },
  pnpm: (b) => { const at = "node_modules/.pnpm/pdep@1.0.0/node_modules/pdep"; b.t.give(`${at}/package.json`, '{"name":"pdep","version":"1.0.0","type":"module","main":"./a.js"}'); b.t.give(`${at}/a.js`, W("dep")); b.t.link(at, "node_modules/pdep"); b.t.give("src/pn.ts", `import "pdep";\n${W("a")}`); b.imports.push(b.pick(["pdep", "../src/pn"])); },
  aliasBare: (b, i) => { b.targets.push("src/x"); b.cfg.alias.push(`{ find: "bare${i}", replacement: join(d, "src/x") }`); b.t.give(`src/x${b.pick(CODE)}`, W("a")); b.imports.push(`bare${i}`); },
  hash: (b, i) => { (b.manifest.imports ??= {} as any)[`#h${i}`] = b.pick<unknown>(["./src/x.ts", { default: "./src/x.ts" }, ["./src/a.ts", "./src/x.ts"]]); b.t.give("src/x.ts", W("a")); b.imports.push(`#h${i}`); },
  hashStar: (b, i) => { const one = b.r() < 0.6; (b.manifest.imports ??= {} as any)[`#s${i}/*`] = one ? "./src/*.ts" : ["./one/*.ts", "./src/*.ts"]; b.t.give("src/x.ts", W("a")); b.imports.push(`#s${i}/x`); },
  self: (b) => { b.manifest.name = "me"; b.manifest.exports = b.pick<unknown>(["./src/x.ts", { ".": "./src/x.ts", "./*": "./src/*.ts" }]); b.t.give("src/x.ts", W("a")); b.imports.push("me"); },
  workspace: (b) => { const n = b.pick(["lib", "@s/lib"]); const m = b.pick<object>([{ exports: "./a.ts" }, { main: "./a" }, { main: "./dist/a.js" }, { exports: { ".": ["./dist/a.js", "./a.ts"] } }, { exports: { ".": { import: "./a.ts", default: "./b.ts" } } }, { module: "./a.ts", main: "./b.ts" }, {}, { exports: { ".": "./a.ts" }, type: "module" }]); b.t.give("packages/lib/package.json", JSON.stringify({ name: n, ...m })); for (const f of ["a", "b", "index"]) b.t.give(`packages/lib/${f}.ts`, W(f)); b.t.link("packages/lib", `node_modules/${n}`); b.imports.push(n); },
  workspaceStar: (b) => { const one = b.r() < 0.7; b.t.give("packages/con/package.json", JSON.stringify({ name: "@s/con", exports: { ".": "./src/index.ts", "./index": null, "./*.test": null, "./*": one ? "./src/*.ts" : b.pick<unknown>([["./dist/*.js", "./src/*.ts"], { import: "./src/*.ts", default: "./dist/*.js" }]) } })); b.t.give("packages/con/src/index.ts", `export * from "./work.ts";\n`); b.t.give("packages/con/src/work.ts", W("w")); b.t.link("packages/con", "node_modules/@s/con"); b.imports.push(b.pick(["@s/con", "@s/con/work"])); },
  installed: (b) => { b.t.give("node_modules/dep/package.json", '{"name":"dep","version":"1.0.0","type":"module","main":"./a.js"}'); b.t.give("node_modules/dep/a.js", W("dep")); b.imports.push("dep"); },
  nested: (b) => { b.t.give("packages/lib/package.json", '{"name":"lib","exports":"./a.ts"}'); b.t.give("packages/lib/a.ts", `import "dep";\n${W("a")}`); b.t.give("node_modules/dep/package.json", '{"name":"dep","version":"1.0.0","type":"module","main":"./a.js"}'); b.t.give("node_modules/dep/a.js", W("dep")); b.t.link("packages/lib", "node_modules/lib"); b.imports.push("../packages/lib/a"); },
  fileLink: (b, i) => { b.t.give("real/a.ts", W("a")); b.t.give("real/b.ts", W("b")); b.t.link("real/a.ts", `src/l${i}.ts`); b.imports.push(`../src/l${i}`); },
  folderLink: (b, i) => { b.t.give("one/x.ts", W("one")); b.t.give("two/x.ts", W("two")); b.t.link("one", `src/f${i}`); b.imports.push(`../src/f${i}/x`); },
  glob: (b, i) => { b.t.give(`src/m${i}.ts`, `const m = import.meta.glob("./*.ts", { eager: true });\nexport const which = String(m);\n`); b.imports.push(`../src/m${i}`); },
  template: (b, i) => { b.t.give(`src/t${i}.ts`, 'const n = "x";\nexport const load = () => import(`./${n}.ts`);\n' + W("t")); b.t.give("src/x.ts", W("a")); b.imports.push(`../src/t${i}`); },
  raw: (b) => { b.t.give("src/text.css", "a{}"); b.imports.push(b.pick(["../src/text.css?raw", "../src/text.css", "../src/text.css?inline"])); },
  rooted: (b) => { const n = b.pick(NAMES); b.t.give(`src/${n}.ts`, W("a")); b.imports.push(b.pick([`/src/${n}`, `/src/${n}.ts`])); },
  publicFile: (b, i) => { b.t.give("public/seen.js", W("p")); b.t.give("public/pic.svg", "<svg/>"); b.t.give(`src/p${i}.ts`, `import("${b.pick(["/seen.js", "/pic.svg", "/seen"])}").catch(() => 0);\n${W("p")}`); b.imports.push(`../src/p${i}`); },
  mocked: (b, i) => { const n = b.pick(NAMES); b.t.give(`src/${n}.ts`, W("a")); b.t.give(`test/mock${i}.ts`, "export const m = 1;\n"); b.cfg.head.push(""); b.imports.push(`mock:../src/${n}`); if (b.r() < 0.5) b.t.give(`src/__mocks__/${n}.ts`, W("mock")); },
  setup: (b, i) => { const n = b.pick(NAMES); b.t.give(`src/${n}.ts`, W("a")); b.t.give(`setup${i}.ts`, `import "./src/${n}";\n`); b.cfg.test.push(`setupFiles: ["./setup${i}.ts"]`); },
  extensions: (b) => { b.cfg.resolve.push(`extensions: ${b.pick(['[".tsx", ".ts", ".js"]', '[".js", ".ts"]'])}`); b.t.give("src/x.ts", W("a")); b.imports.push("../src/x"); },
  extensionsLong: (b) => { b.cfg.resolve.push('extensions: [".web.ts", ".ts"]'); b.walked.push("extension"); b.t.give("src/x.ts", W("a")); b.imports.push("../src/x"); },
  tsPaths: (b) => { b.cfg.resolve.push("tsconfigPaths: true"); b.walked.push("tsconfigPaths"); b.t.give("tsconfig.json", '{"compilerOptions":{"baseUrl":".","paths":{"~/*":["./one/*","./src/*"]}},"include":["**/*.ts"]}'); b.t.give("src/x.ts", W("a")); b.imports.push("~/x"); },
  tsconfigOnly: (b) => { b.t.give("tsconfig.json", '{"compilerOptions":{"baseUrl":".","paths":{"@/*":["./src/*"]},"jsx":"react-jsx"},"include":["**/*.ts"]}'); b.t.give("src/x.tsx", W("a")); b.imports.push("../src/x"); },
  plugin: (b) => { b.cfg.head.push('import { existsSync } from "node:fs";'); b.cfg.plugins.push('{ name: "mine", resolveId: (s) => s.startsWith("p/") ? [join(d, "one", s.slice(2) + ".ts"), join(d, "src", s.slice(2) + ".ts")].find((f) => existsSync(f)) : undefined }'); b.walked.push("plugin"); b.t.give("src/x.ts", W("a")); b.imports.push("p/x"); },
  conditions: (b) => { b.cfg.resolve.push('conditions: ["source"]'); b.t.give("packages/cond/package.json", '{"name":"cond","exports":{".":{"source":"./src/a.ts","default":"./dist/a.js"}}}'); b.t.give("packages/cond/src/a.ts", W("a")); b.t.link("packages/cond", "node_modules/cond"); b.imports.push("cond"); },
  mainFields: (b) => { b.cfg.resolve.push('mainFields: ["source", "main"]'); b.t.give("packages/mf/package.json", '{"name":"mf","source":"./src/a.ts","main":"./dist/a.js"}'); b.t.give("packages/mf/src/a.ts", W("a")); b.t.link("packages/mf", "node_modules/mf"); b.imports.push("mf"); },
  keepLinks: (b) => { b.walked.push("preserveSymlinks"); b.cfg.resolve.push("preserveSymlinks: true"); b.t.give("packages/kept/package.json", '{"name":"kept","exports":"./a.ts"}'); b.t.give("packages/kept/a.ts", `import "./near";\n${W("a")}`); b.t.give("packages/kept/near.ts", W("n")); b.t.link("packages/kept", "node_modules/kept"); b.imports.push("kept"); },
  dedupe: (b) => { b.cfg.resolve.push('dedupe: ["dep"]'); b.t.give("packages/dd/a.ts", 'import "dep";\n' + W("a")); b.t.give("node_modules/dep/package.json", '{"name":"dep","version":"1.0.0","type":"module","main":"./a.js"}'); b.t.give("node_modules/dep/a.js", W("dep")); b.imports.push("../packages/dd/a"); },
};
/** The change. Names come from what the walk lists most of the time, so that a change can matter. */
const changes: Record<string, (b: Build, list: string[]) => string | null> = {
  twin: (b, l) => { const p = b.pick(l); const s = b.pick([p.slice(0, p.length - extname(p).length), p, dirname(p)]); if (s === "." || s === "") return null; const q = s + b.pick(EXTS); return add(b, q); },
  /** What an alias with a group leads to: gone, a folder with an index, a link, another ending, or a new neighbour. */
  groupTarget: (b) => { const all = ["packages/lib/src/index.ts", "plugins/rep/src/screen/index.tsx"].filter((p) => b.t.has(p)); if (!all.length) return null; const p = b.pick(all), how = b.pick(["gone", "folder", "emptyFolder", "link", "ending", "neighbour", "wholeGone", "parentLink"]);
    const text = readFileSync(b.t.at(p), "utf8"), bare = p.slice(0, p.length - extname(p).length);
    if (how === "wholeGone") rmSync(b.t.at(p.split("/").slice(0, 2).join("/")), { recursive: true });
    else if (how === "neighbour") return add(b, bare + b.pick(EXTS.filter((e) => e !== extname(p))));
    else if (how === "parentLink") { const d = dirname(p); renameSync(b.t.at(d), b.t.at("moved")); b.t.link("moved", d); }
    else { rmSync(b.t.at(p)); if (how === "folder") { b.t.write(`${p}/index.ts`, W("f")); } if (how === "emptyFolder") mkdirSync(b.t.at(p)); if (how === "link") { b.t.write("elsewhere.ts", text); b.t.link("elsewhere.ts", p); } if (how === "ending") b.t.write(bare + b.pick([".js", ".mts", extname(p) === ".ts" ? ".tsx" : ".ts"]), text); }
    return `${p} ${how}`; },
  /** Beside or in place of what a folder alias leads to: a nearer ending, an index file, a manifest. */
  folderTarget: (b) => { const all = b.t.all("src").filter((e) => !e.link && e.p !== "src"); if (!all.length) return null; const e = b.pick(all), s = e.dir ? e.p : e.p.slice(0, e.p.length - extname(e.p).length);
    const how = b.pick(["ending", "index", "manifest", "twinOfFolder"]); if (how === "ending" || how === "twinOfFolder") return add(b, s + b.pick([".js", ".mjs", ".mts", ".tsx", ".ts", ".jsx", ".json"])); if (how === "index") return add(b, `${s}/index${b.pick([".js", ".mjs", ".mts", ".tsx", ".ts", ".jsx", ".json"])}`);
    b.t.give(`${s}/other.ts`, W("o")); return add(b, `${s}/package.json`) && (b.t.write(`${s}/package.json`, '{"main":"./other.ts"}'), `${s}/package.json main other`); },
  asFolder: (b, l) => { const p = b.pick(l); const s = p.slice(0, p.length - extname(p).length); return add(b, `${b.pick([s, p, dirname(p)])}/index${b.pick(CODE)}`); },
  manifest: (b, l) => { const f = dirname(b.pick(l)), p = join(f, "package.json"); if (installed(p)) return null; const t = b.pick(b.t.all(f === "." ? "" : f).filter((e) => !e.dir && !e.p.includes("package.json")).concat({ p: join(f, "new.ts"), link: false, dir: false })); const to = `./${relative(f, t.p)}`; const old = json(b.t.at(p)); const name = Object.keys((old?.imports as object) ?? {})[0] ?? "#h0"; const next = b.pick<object>([{ ...old, main: to }, { ...old, exports: to }, { ...old, exports: { ".": to } }, { ...old, exports: [to] }, { ...old, module: to }, { ...old, imports: { [name]: to } }, { ...old, type: old?.type === "module" ? "commonjs" : "module" }, { ...old, browser: to }, { ...old, name: b.pick(["me", "lib", "x"]) }, { ...old, exports: { "./*": "./*.ts" } }, {}]); b.t.write(p, JSON.stringify(next)); return `${p} ${JSON.stringify(next)}`; },
  tsconfig: (b, l) => { const f = dirname(b.pick(l)); const p = join(f, b.pick(["tsconfig.json", "tsconfig.json", "jsconfig.json"])); const t = b.pick(['{"compilerOptions":{"baseUrl":".","paths":{"@/*":["./*"],"~/*":["./*"],"../src/*":["./*"]}}}', '{"extends":"./nope.json"}', '{"compilerOptions":{"jsx":"preserve","experimentalDecorators":true}}', "{}"]); b.t.write(p, t); return `${p} ${t}`; },
  relink: (b) => { const links = b.t.all().filter((e) => e.link); if (!links.length) return null; const e = b.pick(links); const isDir = statSync(b.t.at(e.p), { throwIfNoEntry: false })?.isDirectory() ?? true; const to = b.pick(b.t.all().filter((x) => !x.link && x.dir === isDir && !e.p.startsWith(`${x.p}/`))); if (!to) return null; b.t.link(to.p, e.p); return `${e.p} -> ${to.p}`; },
  copyOfLink: (b) => { const links = b.t.all().filter((e) => e.link); if (!links.length) return null; const e = b.pick(links); const real = join(dirname(b.t.at(e.p)), readlinkSync(b.t.at(e.p))); rmSync(b.t.at(e.p)); cpSync(real, b.t.at(e.p), { recursive: true }); return `${e.p} is a copy`; },
  linkInstead: (b, l) => { const p = b.pick(l); if (!b.t.has(p) || p === TEST || p.startsWith("vitest.config") || installed(p)) return null; const to = b.pick(b.t.all().filter((e) => !e.dir && !e.link && e.p !== p)); b.t.link(to.p, p); return `${p} -> ${to.p}`; },
  nearer: (b, l) => { const f = dirname(b.pick(l)); if (f === ".") return null; /* an install */ const n = b.pick(["lib", "@s/lib", "@s/con", "dep", "pdep", "cond", "gone", "@s/gone", "kept", "mf", "one0", "me"]); const at = `${f === "." ? "" : `${f}/`}node_modules/${n}`; if (b.t.has(at)) return null; b.t.write(`${at}/package.json`, JSON.stringify({ name: n, version: "2.0.0", type: "module", main: "./a.js" })); b.t.write(`${at}/a.js`, W("near")); b.t.write(`${at}/work.js`, W("near")); return at; },
  nearerLink: (b, l) => { const f = dirname(b.pick(l)); const n = b.pick(["lib", "dep", "@s/con"]); const at = `${f === "." ? "" : `${f}/`}node_modules/${n}`; const to = b.pick(b.t.all().filter((e) => e.dir && !at.startsWith(e.p) && !e.p.startsWith("node_modules"))); if (!to || b.t.has(at)) return null; b.t.link(to.p, at); return `${at} -> ${to.p}`; },
  publicFile: (b, l) => add(b, `public/${b.pick(["gone.js", "gone.svg", "seen", "seen.js", ...l.slice(0, 6)])}`),
  target: (b) => { const all = b.t.all().filter((e) => e.p.endsWith("package.json")); if (!all.length) return null; const e = b.pick(all); const text = readFileSync(b.t.at(e.p), "utf8"); const ts = [...text.matchAll(/"(\.\/[^"]*)"/g)].map((m) => m[1]!.replace("*", b.pick(["x", "work", "index"]))); if (!ts.length) return null; const q = join(dirname(e.p), b.pick(ts)); return add(b, q + b.pick(["", "", ".js", "/index.js", ".ts"])); },
  remove: (b, l) => { const p = b.pick([...l, ...b.t.all().filter((e) => !e.dir).map((e) => e.p)]); if (!b.t.has(p) || p === TEST || p.startsWith("vitest.config") || installed(p)) return null; rmSync(b.t.at(p), { recursive: true }); return p; },
  caseOnly: (b, l) => { const p = b.pick(l); if (!b.t.has(p) || p === TEST || p.startsWith("vitest.config")) return null; const q = join(dirname(p), basename(p).toUpperCase()); if (q === p || b.t.has(q) || installed(p)) return null; renameSync(b.t.at(p), b.t.at(q)); return `${p} is ${q}`; },
  mockFile: (b, l) => { const p = b.pick(l.filter((x) => /^(src|packages)/.test(x))); return p ? add(b, join(dirname(p), "__mocks__", basename(p))) : null; },
  unrelated: (b) => add(b, b.pick(["docs/n.md", "src/zz.ts", "test/zz.test.ts", "zz.ts", "packages/zz/index.ts"])),
  moveTarget: (b, l) => { const p = b.pick(l); if (!b.t.has(p) || p === TEST || p.startsWith("vitest.config")) return null; const q = p.slice(0, p.length - extname(p).length) + b.pick(CODE); if (b.t.has(q) || installed(p)) return null; renameSync(b.t.at(p), b.t.at(q)); return `${p} is ${q}`; },
};
/** An installed package changed in place: an install, which the key does not promise to see. */
const installed = (p: string) => p.startsWith("node_modules/dep/") || p.startsWith("node_modules/.pnpm/");
function add(b: Build, p: string) { try { if (b.t.has(p) || installed(p) || p.startsWith("..") || p.startsWith("vitest.config")) return null; b.t.write(p, body(extname(p), "new")); return p; } catch { return null; } }
const json = (f: string): Record<string, unknown> | null => { try { return JSON.parse(readFileSync(f, "utf8")); } catch { return null; } };

const hash = (f: string) => { try { return statSync(f).isFile() ? createHash("sha256").update(readFileSync(f)).digest("hex").slice(0, 12) : "dir"; } catch { return null; } };
function names(d: string) { try { return readdirSync(d, { withFileTypes: true }).filter((e) => e.name !== ".squeal-logs"); } catch { return []; } }
const stem = (n: string) => n.toLowerCase().replace(/\.[^.]*$/, "");
const deepLinks = (root: string, dir = ""): string[] => names(join(root, dir)).filter((e) => e.name !== "node_modules" && e.name !== ".git").flatMap((e) => { const p = dir ? `${dir}/${e.name}` : e.name; return e.isSymbolicLink() ? [`${p} -> ${readlinkSync(join(root, p))}`] : e.isDirectory() ? deepLinks(root, p) : []; }).sort();
/** What decides beside the bytes of the listed paths, and whether a pattern with several targets is near. */
function beside(root: string, list: readonly string[], targets: readonly string[]) {
  const out: Record<string, unknown> = {};
  const seen = new Set<string>();
  let pattern: "none" | "plain" | "several" = "none";
  /** Relative targets that a manifest names. */
  const leaves = (v: unknown, star = false): string[] => {
    if (typeof v === "string") { if (star || v.includes("*")) { if (pattern === "none") pattern = "plain"; return []; } return v.startsWith("#") ? [] : [v]; }
    if (!v || typeof v !== "object") return [];
    if (star) { pattern = "several"; return []; }
    return Object.entries(v).flatMap(([k, x]) => leaves(x, k.includes("*")));
  };
  /** An import of a folder reads its manifest and its index file. */
  const inside = (c: string) => {
    if (!statSync(join(root, c), { throwIfNoEntry: false })?.isDirectory()) return;
    out[`i ${c}`] = names(join(root, c)).filter((e) => stem(e.name) === "index" || e.name === "package.json").map((e) => e.name).sort();
    look(`${c}/package.json`);
  };
  const look = (p: string) => {
    for (let c = p; c !== "." && c !== "/" && !c.startsWith(".."); c = dirname(c)) {
      const d = dirname(c);
      if (seen.has(c)) return;
      seen.add(c);
      const b = basename(c).toLowerCase();
      inside(c);
      const near = names(join(root, d)).filter((e) => { const l = e.name.toLowerCase(); return l === b || l === stem(b) || stem(l) === stem(b) || stem(l) === b; });
      out[c] = near.map((e) => (e.isSymbolicLink() ? `${e.name} -> ${readlinkSync(join(root, d, e.name))}` : e.isDirectory() ? `${e.name}/` : e.name)).sort();
      for (const m of ["package.json", "tsconfig.json", "jsconfig.json"]) {
        const at = d === "." ? m : `${d}/${m}`;
        if (`m ${at}` in out) continue;
        out[`m ${at}`] = hash(join(root, at));
        if (m !== "package.json" || out[`m ${at}`] === null) continue;
        const { main, module, exports, imports, browser, source } = json(join(root, at)) ?? {};
        for (const l of leaves({ main, module, exports, imports, browser, source })) if (l.startsWith(".") || l === main || l === module) look(join(d, l));
      }
      if (!(`n ${d}` in out)) out[`n ${d}`] = names(join(root, d, "node_modules")).filter((e) => d !== "." || e.isSymbolicLink() || e.name.startsWith("@"))
        .flatMap((e) => (e.name.startsWith("@") ? names(join(root, d, "node_modules", e.name)).map((x) => ({ n: `${e.name}/${x.name}`, e: x })).filter((x) => d !== "." || x.e.isSymbolicLink()) : [{ n: e.name, e }]))
        .map(({ n, e }) => (e.isSymbolicLink() ? `${n} -> ${readlinkSync(join(root, d, "node_modules", n))}` : n)).sort();
    }
  };
  for (const p of [...list, ...targets]) look(p);
  out.links = deepLinks(root);
  for (const l of deepLinks(root)) look(l.split(" -> ")[0]!);
  const all = (d: string): string[] => names(join(root, d)).flatMap((e) => (e.isDirectory() ? all(`${d}/${e.name}`) : [`${d}/${e.name}`]));
  out.public = [statSync(join(root, "public"), { throwIfNoEntry: false })?.isFile() ? "a file" : "", ...all("public")].sort();
  return { text: JSON.stringify(out), pattern };
}

const walkOf = (c: any) => JSON.stringify({ paths: c.paths, packages: c.packages && { ...c.packages, imports: c.packages.imports.map((x: any) => JSON.stringify(x)).sort(), builtins: [...c.packages.builtins].sort() }, imports: [...(c.imports ?? [])].sort((x: any, y: any) => (x.path < y.path ? -1 : 1)), globs: c.globs });
async function read(root: string) {
  let adapter: any;
  try {
    adapter = await createVitestAdapter({ root });
    const walk = await adapter.closure({ project: "", path: TEST });
    const env = JSON.stringify((await adapter.environment()).map((e: any) => ({ ...e, packages: undefined, imports: undefined }))).replaceAll(root, "<root>");
    return { walk, env };
  } catch (e) { return { error: String(e).slice(0, 200) }; } finally { await adapter?.close(); }
}
/** Imports that led nowhere: a package that is no installed folder above its importer, a source without its own entry. */
function lost(root: string, walk: any): string[] {
  const out: string[] = [];
  for (const { from, name } of walk.packages?.imports ?? []) {
    let kind = "";
    for (let d = from; kind === ""; d = dirname(d)) {
      try { const at = join(root, d, "node_modules", name); kind = lstatSync(at).isSymbolicLink() && !relative(realpathSync(root), realpathSync(at)).startsWith("node_modules/") ? "link" : "folder"; } catch {}
      if (d === "." || d === "" || d === "/") break;
    }
    if (kind === "" && existsSync(join(dirname(dirname(root)), "node_modules", name))) kind = "folder";
    if (kind !== "folder") out.push("lost package");
  }
  const own = new Set((walk.imports ?? []).map((i: any) => i.path));
  for (const i of walk.imports ?? []) for (const t of [...i.static, ...i.dynamic]) if (!own.has(t)) out.push("lost source");
  // `#name/*` without its target: the walk does not report it, so the runner has to when this is built.
  const said = readFileSync(join(root, TEST), "utf8");
  const manifest = json(join(root, "package.json"))?.imports as Record<string, unknown> | undefined;
  for (const [, name] of said.matchAll(/from "(#[^"]+)"/g)) {
    const hit = Object.entries(manifest ?? {}).find(([k]) => k === name || (k.endsWith("*") && name!.startsWith(k.slice(0, -1))));
    const star = hit?.[0].endsWith("*") ? name!.slice(hit[0].length - 1) : "";
    if (!hit || !JSON.stringify(hit[1]).match(/"\.[^"]*"/g)?.some((t) => walk.paths.includes(join(JSON.parse(t).replace("*", star))) && existsSync(join(root, JSON.parse(t).replace("*", star))))) out.push("lost #");
  }
  // A file whose own reading failed says nothing about its imports.
  for (const p of walk.paths) if ((p === TEST || /^setup\d\.ts$/.test(p)) && !own.has(p)) out.push("lost root");
  return [...new Set(out)];
}
function make(seed: number, root: string) {
  const r = random(seed);
  const pick = <T,>(l: readonly T[]): T => l[Math.floor(r() * l.length)]!;
  const b: Build = { t: new Tree(root), r, pick, cfg: { alias: [], resolve: [], plugins: [], test: [], head: [] }, imports: [], walked: [], targets: [], manifest: { type: "module" } };
  const chosen: string[] = [];
  const count = 2 + Math.floor(r() * 2);
  if (focus) { chosen.push(pick(["aliasGroup", "aliasGroupTsx", "aliasFolder", "aliasFolderDeep"])); }
  while (chosen.length < count) { const n = pick(Object.keys(pieces)); if (!chosen.includes(n)) chosen.push(n); }
  // A setting that two pieces give would be a syntax fault in the config.
  chosen.forEach((n, i) => pieces[n]!(b, i));
  b.t.write("package.json", JSON.stringify(b.manifest));
  const seenKey = new Set<string>();
  const settings = b.cfg.resolve.filter((x) => { const k = x.split(":")[0]!; if (seenKey.has(k)) return false; seenKey.add(k); return true; });
  b.t.write("vitest.config.mjs", `import { join } from "node:path";\n${b.cfg.head.join("\n")}\nconst d = import.meta.dirname;\nexport default { plugins: [${b.cfg.plugins}], resolve: { ${[...settings, `alias: [${b.cfg.alias}]`]} }, test: { include: ["test/**/*.test.ts"], ${b.cfg.test} } };\n`);
  const mocks = b.imports.filter((s) => s.startsWith("mock:")).map((s) => s.slice(5));
  b.t.write(TEST, `import { it, vi } from "vitest";\n${mocks.map((s) => `vi.mock("${s}");\n`).join("")}${b.imports.map((s, i) => `import * as m${i} from "${s.replace(/^mock:/, "")}";\n`).join("")}it("reads", () => void [${b.imports.map((_, i) => `m${i}`)}]);\n`);
  return { b, chosen };
}

for (let seed = Number(first); seed < Number(first) + Number(bases); seed++) {
  const put = (row: object) => appendFileSync(OUT!, `${JSON.stringify(row)}\n`);
  const at = (k: string) => join(area!, `g${process.pid}-${seed}-${k}`);
  const made: string[] = [];
  try {
    made.push(at("a"));
    const a = make(seed, at("a"));
    const ra: any = await read(at("a"));
    if (ra.error) { put({ seed, pieces: a.chosen, error: ra.error }); continue; }
    for (let k = 0; k < Number(per); k++) {
      const root = at(String(k));
      made.push(root);
      const c = make(seed, root).b;
      // Its own chance for each change, and the same project.
      const r = random(seed * 1009 + k * 7919 + 17);
      const b: Build = { ...c, r, pick: (l) => l[Math.floor(r() * l.length)]! };
      let kind = "", what: string | null = null;
      const list: string[] = [...ra.walk.paths, ...ra.walk.paths, ...b.t.all().filter((e) => !e.dir).map((e) => e.p)];
      for (let tries = 0; what === null && tries < 40; tries++) { kind = b.pick(focus && r() < 0.8 ? ["groupTarget", "folderTarget"] : Object.keys(changes)); try { what = changes[kind]!(b, list); } catch { what = null; } }
      const rb: any = await read(root);
      for (const [way, x, y, rx, ry] of [["comes", at("a"), root, ra, rb], ["goes", root, at("a"), rb, ra]] as any[]) {
        if (rx.error) continue;
        const paths: string[] = rx.walk.paths;
        const bytes = (d: string) => JSON.stringify(paths.map((p) => hash(join(d, p))));
        const [bx, by] = [beside(x, paths, a.b.targets), beside(y, paths, a.b.targets)];
        const always = [...a.b.walked, ...lost(x, rx.walk), ...(rx.walk.globs?.length ? ["globs"] : []), ...(rx.walk.imports === undefined ? ["incomplete"] : []), ...(bx.pattern === "several" ? ["pattern"] : [])];
        const same = !ry.error && walkOf(rx.walk) === walkOf(ry.walk);
        const equal = !ry.error && rx.env === ry.env && bytes(x) === bytes(y) && bx.text === by.text;
        put({ seed, k, way, pieces: a.chosen, kind, what, same, equal, always, plain: bx.pattern === "plain", yError: ry.error, listed: bytes(x) === bytes(y),
          ...(equal && !same ? { diff: { x: rx.walk, y: ry.walk } } : {}) });
      }
      // An error of the changed project hides the env: say so when the rest is equal.
      if (rb.error) { const p = ra.walk.paths; if (JSON.stringify(p.map((q: string) => hash(join(at("a"), q)))) === JSON.stringify(p.map((q: string) => hash(join(root, q)))) && beside(at("a"), p, a.b.targets).text === beside(root, p, a.b.targets).text) put({ seed, k, way: "comes", pieces: a.chosen, kind, what, blind: true, always: a.b.walked, yError: rb.error }); }
    }
  } catch (e) { put({ seed, harness: String((e as Error).stack).slice(0, 500) }); } finally { for (const d of made) rmSync(d, { recursive: true, force: true }); }
}
process.exit(0);
