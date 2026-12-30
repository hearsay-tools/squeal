import { existsSync, mkdirSync, realpathSync, symlinkSync, writeFileSync } from "node:fs";
import { dirname, join, posix } from "node:path";

let state = Math.imul(Number(process.env.SEED ?? 1), 0x9e3779b1);
/** mulberry32: neighbouring seeds have nothing in common. */
export const rnd = () => {
  state = (state + 0x6d2b79f5) | 0;
  let t = Math.imul(state ^ (state >>> 15), 1 | state);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
export const pick = <T,>(all: readonly T[]): T => all[Math.floor(rnd() * all.length) % all.length] as T;
export const chance = (p: number) => rnd() < p;
const DIRS = ["src", "src/a", "src/a/b", "src/d", "lib", "lib/n", "packages/p", "packages/p/src", "packages/p/lib", "public", "al"];
export const NAMES = ["a", "b", "d", "index", "x", "one", "a.b", "main"];
export const EXTS = [".ts", ".tsx", ".js", ".mjs", ".cjs", ".mts", ".css", ".txt", ".svg", "", ".js.jsx", ".js.ts", ".mjs.ts", ".jsx.tsx"];
const CODE = /\.[cm]?[jt]sx?$/;
export const somePath = () => {
  const deep = chance(0.12) ? `/${pick(NAMES)}` : "";
  return `${pick(DIRS)}${deep}/${pick(NAMES)}${chance(0.1) ? pick([".js", ".js", ".mjs", ".jsx"]) : ""}${chance(0.75) ? pick([".ts", ".js", ".mjs", ".tsx"]) : pick(EXTS)}`;
};
/** A specifier that may mean this path, from a file in `from`. */
const meant = (path: string, from: string): string => {
  let to = path;
  if (chance(0.7)) to = to.replace(/\.[a-z]+$/, "");
  else if (chance(0.3)) to = to.replace(/\.ts$/, ".js").replace(/\.tsx$/, ".jsx");
  if (/\/index$/.test(to) && chance(0.7)) to = posix.dirname(to);
  const r = rnd();
  if (r < 0.1 && to.startsWith("src/")) return `@/${to.slice(4)}`;
  if (r < 0.15) return `/${to.replace(/^public\//, "")}`;
  if (r < 0.2 && to.startsWith("src/")) return `#int/${to.slice(4)}`;
  if (r < 0.2 && to.startsWith("packages/p/")) return `opt/${to.slice(11)}`;
  // Named like a module of Node: the runner tells only `path`.
  if (r < 0.3 && to.startsWith("lib/")) return `path/${to.slice(4)}`;
  if (r < 0.3 && to.startsWith("packages/p/")) return `@w/p/${to.slice(11)}`;
  const rel = posix.relative(from, to) || ".";
  return rel.startsWith(".") ? rel : `./${rel}`;
};
const line = (from: string, test: boolean): string => {
  const folder = () => { const to = posix.relative(from, pick(["packages/p", "packages/p", "src/d", "src/d", "lib", "src/a", "al"])) || "."; return to.startsWith(".") ? to : `./${to}`; };
  const s = JSON.stringify(chance(0.15) ? folder() : chance(0.12) ? pick(["@w/p", "@w/p", "#one", "named", "none", "@w/q", "react", "opt", "opt/x", "opt/src", "al", "own/src/x", "al-x", "al-d", "al-one", "al-x/a", "path/x", "path/one", "path/n"]) : meant(somePath(), from));
  const forms = [`import ${s};`, `import ${s};`, `import ${s};`, `export * from ${s};`, `import(${s}).catch(() => 0);`,
    `import ${s.slice(0, -1)}?raw";`, `try { require(${s}); } catch {}`, `try { require.resolve(${s}); } catch {}`,
    `import { createRequire as c${Math.floor(rnd() * 1e6)} } from "node:module";`, `new URL(${s}, import.meta.url);`,
    `import type { T${Math.floor(rnd() * 1e6)} } from ${s};`];
  if (chance(0.03)) return pick([`import.meta.glob("./*.ts");`, `(import.meta as any).glob("./**/*.js");`, "const n = 'x'; import(`./${n}.ts`).catch(() => 0);"]);
  if (test) forms.push(`vi.mock(${s});`, `vi.mock(${s}, () => ({}));`, `vi.importActual(${s}).catch(() => 0);`, `vi.mock(import(${s}), () => ({}));`);
  return pick(forms);
};
export const content = (path: string): string => {
  const from = posix.dirname(path);
  if (path.endsWith(".css")) return chance(0.5) ? `@import "${meant(`${pick(DIRS)}/${pick(NAMES)}.css`, from).replace(/^(?![./])/, "./")}"; a { color: red }` : "a { color: red }";
  if (!CODE.test(path)) return "text";
  const n = Math.floor(rnd() * 4);
  return `${Array.from({ length: n }, () => line(from, false)).join("\n")}\nexport const v${Math.floor(rnd() * 1e6)} = 1;\n`;
};
const target = (all: string[]) => `./${pick(all)}${pick([".js", ".ts", "", "/index.js"])}`;
const manifest = (name: string): object => {
  const t = () => target(["main", "x", "src/x", "lib/a", "src/index", "lib"]);
  const out: Record<string, unknown> = { name };
  if (chance(0.5)) out.main = chance(0.5) ? t() : t().slice(2);
  if (chance(0.3)) out.module = t();
  if (chance(0.2)) out.browser = chance(0.5) ? t() : { [t()]: t() };
  if (chance(0.5)) out.exports = pick<unknown>([
    t(), { ".": t(), "./*": "./*.ts" }, { ".": { import: t(), default: t() }, "./src/*": "./src/*.js" }, { ".": [t(), t()] },
    { ".": t(), "./*": { import: "./src/*.ts", default: "./lib/*.js" } }, { ".": t(), "./*": ["./src/*.ts", "./lib/*.ts"] }, { ".": t(), "./src/": "./src/" },
  ]);
  return out;
};


export type Put = (p: string, t: string) => void;
/** A project with six tests at `root`. */
export function make(root: string): Put {
    const put = (p: string, t: string) => { mkdirSync(dirname(join(root, p)), { recursive: true }); writeFileSync(join(root, p), t); };
      mkdirSync(join(root, "node_modules/@w"), { recursive: true });
      for (const m of ["vitest", "vite", "@vitest"]) if (existsSync(join(process.cwd(), "node_modules", m))) symlinkSync(join(process.cwd(), "node_modules", m), join(root, "node_modules", m));
      symlinkSync("../../packages/p", join(root, "node_modules/@w/p"));
      put("package.json", JSON.stringify({ name: "own", type: "module", imports: { "#int/*": pick<unknown>(["./src/*.ts", ["./src/*.js", "./lib/*.ts"], { default: "./src/*.ts" }]), "#one": pick<unknown>(["./src/one.ts", ["./src/one.ts", "./lib/one.ts"], "@w/p"]) } }));
      put("packages/p/package.json", JSON.stringify(manifest("@w/p")));
      if (chance(0.4)) put("src/d/package.json", JSON.stringify(manifest("d")));
      put("vitest.config.mjs", `export default { publicDir: "public", resolve: { alias: [{ find: "@", replacement: import.meta.dirname + ${JSON.stringify(`/${"src"}`)} }, { find: "named", replacement: import.meta.dirname + ${JSON.stringify(`/${pick(["src/x.ts", "src/one", "al"])}`)} }, { find: "opt", replacement: import.meta.dirname + "/node_modules/@w/p" }, { find: "path", replacement: import.meta.dirname + "/lib" }, { find: /^al-([a-z]+)$/, replacement: import.meta.dirname + "/src/$1" }, { find: /^al$/, replacement: import.meta.dirname + ${JSON.stringify(`/${"al"}`)} }] }, test: { include: ["*.test.ts"], cache: false } };`);
      for (let n = 6 + Math.floor(rnd() * 14); n > 0; n--) { const p = somePath(); try { if (!existsSync(join(root, p))) put(p, content(p)); } catch {} }
      if (chance(0.35)) try { symlinkSync("../lib", join(root, "src/a")); } catch {}
      if (chance(0.35)) try { const at = somePath(); mkdirSync(dirname(join(root, at)), { recursive: true }); put("lib/real.ts", content("lib/real.ts")); symlinkSync(posix.relative(posix.dirname(at), "lib/real.ts"), join(root, at)); } catch {}
      for (let n = 0; n < 6; n++) put(`t${n}.test.ts`, `import { test, vi } from "vitest";\n${Array.from({ length: 1 + Math.floor(rnd() * 3) }, () => line("", true)).join("\n")}\ntest("t", () => {});\n`);
      return put;
}
