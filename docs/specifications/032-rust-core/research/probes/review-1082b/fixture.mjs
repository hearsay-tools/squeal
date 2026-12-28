// Review 032-1082 (second reviewer): the generated project and the drawn changes.
// Each feature has its own test files, whose `value` must be 1. A change makes
// another file lead to `value`; `at` names it, so that it can be flipped later.
import { mkdirSync, writeFileSync, readFileSync, rmSync, symlinkSync, existsSync } from 'node:fs';
import { dirname, join } from 'node:path';
export const put = (cwd, path, text) => { const p = join(cwd, path); mkdirSync(dirname(p), { recursive: true }); writeFileSync(p, text); };
const del = (cwd, path) => rmSync(join(cwd, path), { recursive: true });
const js = v => `export const value = ${v};\n`;
const json = v => JSON.stringify({ value: v });
const edit = (cwd, path, change) => { const o = JSON.parse(readFileSync(join(cwd, path), 'utf8')); change(o); put(cwd, path, JSON.stringify(o, null, 2) + '\n'); };
const link = (cwd, path, to) => { rmSync(join(cwd, path), { recursive: true, force: true }); mkdirSync(dirname(join(cwd, path)), { recursive: true }); symlinkSync(to, join(cwd, path)); };
const add = (at, text = js) => ({ at, text, make: (w, v) => put(w, at, text(v)) });
export const FEATURES = {
  near: { from: '../src/near/pick', files: { 'src/near/pick.ts': js(1) }, changes: {
    js: add('src/near/pick.js'), mjs: add('src/near/pick.mjs'),
    tsx: { at: 'src/near/pick.tsx', text: js, make(w, v) { del(w, 'src/near/pick.ts'); put(w, this.at, js(v)); } },
    folder: { at: 'src/near/pick/index.ts', text: js, make(w, v) { del(w, 'src/near/pick.ts'); put(w, this.at, js(v)); } } } },
  index: { from: '../src/idx', files: { 'src/idx/index.ts': js(1) }, changes: {
    file: add('src/idx.ts'), js: add('src/idx/index.js'),
    main: { at: 'src/idx/alt.ts', text: js, make(w, v) { put(w, 'src/idx/package.json', '{"main":"./alt.ts"}'); put(w, this.at, js(v)); } } } },
  alias: { from: '@/al/one', files: { 'src/al/one.ts': js(1) }, changes: { js: add('src/al/one.js'),
    folder: { at: 'src/al/one/index.ts', text: js, make(w, v) { del(w, 'src/al/one.ts'); put(w, this.at, js(v)); } } } },
  regexp: { from: '~al2/x', files: { 'src/al2/x.ts': js(1) }, changes: { mjs: add('src/al2/x.mjs') } },
  aliasFile: { from: 'flavor', files: { 'src/flavor/main.ts': js(1) }, changes: { js: add('src/flavor/main.js') } },
  aliasDisk: { from: 'pickcfg', files: { 'src/cfg/def.ts': js(1) }, changes: { alt: add('src/cfg/alt.ts') } },
  aliasPackage: { from: 'thing', files: {}, changes: {} },
  env: { from: 'envpick', files: { 'src/env/a.ts': js(1), 'src/env/b.ts': js(1), '.env.test': 'VITE_FLAV=a\n' }, changes: {
    b: { at: 'src/env/b.ts', text: js, make(w, v) { put(w, '.env.test', 'VITE_FLAV=b\n'); put(w, this.at, js(v)); } } } },
  exports: { from: '@s/ui', files: { 'packages/ui/package.json': JSON.stringify({ name: '@s/ui', version: '1.0.0', type: 'module', exports: { '.': { import: './src/index.ts', default: './src/index.ts' }, './deep/*': './src/deep/*.ts' } }, null, 2) + '\n', 'packages/ui/src/index.ts': js(1), 'packages/ui/src/deep/d.ts': js(1) }, changes: {
    other: { at: 'packages/ui/src/other.ts', text: js, make(w, v) { edit(w, 'packages/ui/package.json', o => { o.exports['.'].import = './src/other.ts'; }); put(w, this.at, js(v)); } },
    condition: { at: 'packages/ui/src/node.ts', text: js, make(w, v) { edit(w, 'packages/ui/package.json', o => { o.exports['.'] = { node: './src/node.ts', ...o.exports['.'] }; }); put(w, this.at, js(v)); } } } },
  star: { from: '@s/ui/deep/d', files: {}, changes: {
    moved: { at: 'packages/ui/src/deep2/d.ts', text: js, make(w, v) { edit(w, 'packages/ui/package.json', o => { o.exports['./deep/*'] = './src/deep2/*.ts'; }); put(w, this.at, js(v)); } } } },
  main: { from: '@s/old', files: { 'packages/old/package.json': JSON.stringify({ name: '@s/old', version: '1.0.0', type: 'module', main: './lib/main.js' }, null, 2) + '\n', 'packages/old/lib/main.js': js(1), 'packages/old/sub.js': js(1) }, changes: {
    second: { at: 'packages/old/lib/second.js', text: js, make(w, v) { edit(w, 'packages/old/package.json', o => { o.main = './lib/second.js'; }); put(w, this.at, js(v)); } },
    exports: { at: 'packages/old/lib/third.js', text: js, make(w, v) { edit(w, 'packages/old/package.json', o => { o.exports = { '.': './lib/third.js', './sub': './sub.js' }; }); put(w, this.at, js(v)); } } } },
  sub: { from: '@s/old/sub', files: {}, changes: { mjs: { at: 'packages/old/sub.mjs', text: js, make(w, v) { del(w, 'packages/old/sub.js'); put(w, this.at, js(v)); } } } },
  imports: { from: '#imp', files: { 'src/imp/a.ts': js(1) }, changes: {
    b: { at: 'src/imp/b.ts', text: js, make(w, v) { edit(w, 'package.json', o => { o.imports['#imp'] = './src/imp/b.ts'; }); put(w, this.at, js(v)); } },
    nearer: { at: 'tests/local-imp.ts', text: js, make(w, v) { put(w, 'tests/package.json', '{"type":"module","imports":{"#imp":"./local-imp.ts"}}\n'); put(w, this.at, js(v)); } } } },
  nearer: { from: '../packages/app/src/use', files: { 'packages/app/package.json': '{"name":"@s/app","version":"1.0.0","type":"module"}\n', 'packages/app/src/use.ts': "export { value } from '@s/ui';\n", 'packages/ui2/package.json': '{"name":"@s/ui2","version":"1.0.0","type":"module","main":"./index.js"}\n', 'packages/ui2/index.js': js(1) }, changes: {
    link: { at: 'packages/ui2/index.js', text: js, make(w, v) { put(w, this.at, js(v)); link(w, 'packages/app/node_modules/@s/ui', '../../../ui2'); } } } },
  symlink: { from: '../src/link/v', files: { 'real/one/v.ts': js(1), 'real/two/v.ts': js(1) }, links: { 'src/link': '../real/one' }, changes: {
    two: { at: 'real/two/v.ts', text: js, make(w, v) { link(w, 'src/link', '../real/two'); put(w, this.at, js(v)); } } } },
  tsconfig: { from: '../src/tc/main', files: { 'src/tc/main.ts': "import { Side } from './side';\nexport const value = (globalThis as any).__tc ?? 1;\n", 'src/tc/side.ts': side(1) }, changes: {
    base: { at: 'src/tc/side.ts', text: side, make(w, v) { put(w, 'tsconfig.base.json', '{\n  // kept imports\n  "compilerOptions": { "verbatimModuleSyntax": true },\n}\n'); put(w, this.at, side(v)); } },
    nearer: { at: 'src/tc/side.ts', text: side, make(w, v) { put(w, 'src/tc/tsconfig.json', '{"compilerOptions":{"verbatimModuleSyntax":true}}\n'); put(w, this.at, side(v)); } } } },
  glob: { from: '../src/gl/main', files: { 'src/gl/main.ts': "const all = import.meta.glob('./g/*.ts', { eager: true });\nexport const value = Object.values(all).every((m: any) => m.value === 1) ? 1 : 0;\n", 'src/gl/g/one.ts': js(1) }, changes: { two: add('src/gl/g/two.ts') } },
  dynamic: { from: '../src/dv/main', files: { 'src/dv/main.ts': dynamic("import(`./d/${name}.ts`)"), 'src/dv/d/one.ts': js(1) }, changes: { two: add('src/dv/d/two.ts') } },
  json: { from: '../src/dat/main', files: { 'src/dat/main.ts': "import d from './d';\nexport const value = (d as any).value;\n", 'src/dat/d.json': json(1) }, changes: { ts: add('src/dat/d.ts', v => `export default { value: ${v} };\n`) } },
  require: { from: '../src/rq/main.js', files: { 'src/rq/main.js': "export const value = require('./dep').value;\n", 'src/rq/dep.json': json(1) }, changes: { js: add('src/rq/dep.js') } },
  setup: { from: '../src/su/read', files: { 'src/su/read.ts': 'export const value = (globalThis as any).__su;\n', 'src/su/flag.ts': 'export const flag = 1;\n', 'tests/setup.ts': "import { flag } from '../src/su/flag';\n(globalThis as any).__su = flag;\n" }, changes: { js: add('src/su/flag.js', v => `export const flag = ${v};\n`) } },
  public: { from: '../src/pub/main', files: { 'src/pub/main.ts': "import t from '/pdata.txt?raw';\nexport const value = Number(t);\n", 'public/pdata.txt': '1' }, changes: { root: add('pdata.txt', v => String(v)) } },
  // What the head does not see, by reading its code. Never drawn in the general rounds.
  castGlob: { fault: true, from: '../src/cg/main', files: { 'src/cg/main.ts': "const all = (import.meta as any).glob('./g/*.ts', { eager: true });\nexport const value = Object.values(all).every((m: any) => m.value === 1) ? 1 : 0;\n", 'src/cg/g/one.ts': js(1) }, changes: { two: add('src/cg/g/two.ts') } },
  lineGlob: { fault: true, from: '../src/lg/main', files: { 'src/lg/main.ts': "const all = import.meta\n  .glob('./g/*.ts', { eager: true });\nexport const value = Object.values(all).every((m: any) => m.value === 1) ? 1 : 0;\n", 'src/lg/g/one.ts': js(1) }, changes: { two: add('src/lg/g/two.ts') } },
  commentImport: { fault: true, from: '../src/ci/main', files: { 'src/ci/main.ts': dynamic("import(/* webpackChunkName: \"lang\" */ `./d/${name}.ts`)"), 'src/ci/d/one.ts': js(1) }, changes: { two: add('src/ci/d/two.ts') } },
  tsReference: { fault: true, from: '../lib/tr/main', files: { 'lib/tr/main.ts': "import { Side } from './side';\nexport const value = (globalThis as any).__tc ?? 1;\n", 'lib/tr/side.ts': side(1), 'lib/tsconfig.json': '{"files":[],"references":[{"path":"./build.json"}]}\n', 'lib/build.json': '{"compilerOptions":{"composite":true},"include":["."]}\n' }, changes: {
    build: { at: 'lib/tr/side.ts', text: side, make(w, v) { put(w, 'lib/build.json', '{"compilerOptions":{"composite":true,"verbatimModuleSyntax":true},"include":["."]}\n'); put(w, this.at, side(v)); } } } },
  constGlob: globbed('kg', "import.meta.glob('./g/*.ts' as const, { eager: true })"),
  bangGlob: globbed('bg', "import.meta.glob!('./g/*.ts', { eager: true })"),
  joinedImport: { fault: true, from: '../src/ji/main', files: { 'src/ji/main.ts': dynamic("import(`./d/` + name + `.ts`)"), 'src/ji/d/one.ts': js(1) }, changes: { two: add('src/ji/d/two.ts') } },
  hashImport: { fault: true, from: '../src/hi/main', files: { 'src/hi/main.ts': "let v = 1;\ntry { v = ((await import(`#hx/two`)) as any).value; } catch {}\nexport const value = v;\n" }, imports: { '#hx/*': './src/hi/d/*.ts' }, changes: { two: add('src/hi/d/two.ts') } },
  classPlugin: { fault: true, from: 'routed', files: { 'conf/route.txt': 'src/cp/a.ts', 'src/cp/a.ts': js(1), 'src/cp/b.ts': js(1) },
    before: "class Routes { name = 'routes'; enforce = 'pre' as const; resolveId(id: string) { if (id === 'routed') return at(readFileSync(at('conf/route.txt'), 'utf8').trim()); } }", config: 'plugins: [new Routes()],',
    changes: { b: { at: 'src/cp/b.ts', text: js, make(w, v) { put(w, 'conf/route.txt', 'src/cp/b.ts'); put(w, this.at, js(v)); } } } },
  mainFields: { fault: true, from: '../src/mf/pkg', files: { 'src/mf/pkg/package.json': '{"type":"module","dev":"./dev.js","main":"./main.js"}', 'src/mf/pkg/main.js': js(1) },
    config: "ssr: { resolve: { mainFields: ['dev', 'module'] } },", changes: { dev: add('src/mf/pkg/dev.js') } },
  computed: { fault: true, from: '../src/co/main', files: { 'conf/flags.json': '{"keep":false}', 'src/co/main.ts': "import { Side } from './side';\nexport const value = (globalThis as any).__tc ?? 1;\n", 'src/co/side.ts': side(1) },
    config: "oxc: { typescript: { onlyRemoveTypeImports: JSON.parse(readFileSync(at('conf/flags.json'), 'utf8')).keep } },",
    changes: { keep: { at: 'src/co/side.ts', text: side, make(w, v) { put(w, 'conf/flags.json', '{"keep":true}'); put(w, this.at, side(v)); } } } },
};
function globbed(at, call, ending = 'ts') {
  return { fault: true, from: `../src/${at}/main`, files: { [`src/${at}/main.ts`]: `const all = ${call};\nexport const value = Object.values(all).every((m: any) => m.value === 1) ? 1 : 0;\n`, [`src/${at}/g/one.${ending}`]: js(1) }, changes: { two: add(`src/${at}/g/two.${ending}`) } };
}
function side(v) { return `export class Side {}\n(globalThis as any).__tc = ${v};\n`; }
function dynamic(load) { return `let all = 1;\nfor (const name of ['one', 'two']) {\n  try { const m: any = await ${load}; if (m.value !== 1) all = 0; } catch {}\n}\nexport const value = all;\n`; }
const SOURCE = 12;
/** `per` test files of each feature, and as many without one. */
export function build(cwd, version, { per = 7, faults = [], projects = false } = {}) {
  const on = Object.entries(FEATURES).filter(([n, f]) => !f.fault || faults.includes(n));
  put(cwd, '.gitignore', 'node_modules\n.squeal-logs\n');
  put(cwd, 'package.json', JSON.stringify({ private: true, type: 'module', imports: Object.assign({ '#imp': './src/imp/a.ts' }, ...on.map(([, f]) => f.imports)), devDependencies: { vitest: version.split('+')[0], vite: version.split('+')[1] ?? '8.4.0', '@s/ui': 'workspace:*', '@s/old': 'workspace:*' } }, null, 2) + '\n');
  put(cwd, 'pnpm-workspace.yaml', 'packages:\n  - "packages/*"\nallowBuilds:\n  esbuild: true\n');
  put(cwd, 'squeal.config.json', JSON.stringify({ baseline: { onStart: 'lookup-then-run-missing' }, coverage: { enabled: false }, complexity: { enabled: false }, vitest: {} }));
  put(cwd, 'tsconfig.json', '{ "extends": "./tsconfig.base.json" }\n');
  put(cwd, 'tsconfig.base.json', '{\n  "compilerOptions": { "strict": true }\n}\n');
  put(cwd, 'vitest.config.ts', `import { defineConfig } from 'vitest/config';
import { loadEnv } from 'vite';
import { existsSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
const here = fileURLToPath(new URL('.', import.meta.url));
const at = (path: string) => resolve(here, path);
const flavor = loadEnv('test', here).VITE_FLAV;
${on.map(([, f]) => f.before ?? '').join('\n')}
export default defineConfig({
${on.map(([, f]) => f.config ?? '').join('\n')}
  resolve: { alias: [
    { find: '@', replacement: at('src') }, { find: /^~(.*)$/, replacement: at('src') + '/$1' },
    { find: 'flavor', replacement: at('src/flavor/main') }, { find: 'thing', replacement: '@s/ui' },
    { find: 'pickcfg', replacement: at(existsSync(at('src/cfg/alt.ts')) ? 'src/cfg/alt.ts' : 'src/cfg/def.ts') },
    { find: 'envpick', replacement: at(\`src/env/\${flavor}.ts\`) } ] },
  test: { pool: 'threads', maxWorkers: 4, setupFiles: ['./tests/setup.ts'],${projects ? '' : " include: ['tests/**/*.test.ts'],"}
${projects ? "    projects: [{ extends: true, test: { name: 'left', include: ['tests/l-*.test.ts'] } }, { extends: true, test: { name: 'right', include: ['tests/r-*.test.ts'] } }]," : ''}
  },
});\n`);
  for (let i = 0; i < SOURCE; i++) put(cwd, `src/shared/s${i}.ts`, `${i ? `import { s${i >> 1 === i ? 0 : i >> 1} as up } from './s${i >> 1}';\n` : 'const up = 0;\n'}export const s${i} = up + 0;\n`);
  let n = 0;
  const testOf = {};
  const test = (name, from) => {
    const path = `tests/${n % 2 ? 'l' : 'r'}-${name}-${n}.test.ts`;
    put(cwd, path, `import { expect, test } from 'vitest';\nimport { s${n % SOURCE} } from '../src/shared/s${n % SOURCE}';\n${from ? `import { value } from '${from}';` : 'const value = 1;'}\ntest('${name} ${n}', () => { expect(s${n % SOURCE}).toBe(0); expect(value).toBe(1); });\n`);
    (testOf[name] ??= []).push(path); n++;
  };
  for (const [name, f] of on) {
    for (const [p, t] of Object.entries(f.files)) put(cwd, p, t);
    for (const [p, to] of Object.entries(f.links ?? {})) link(cwd, p, to);
  }
  for (let i = 0; i < per; i++) for (const [name, f] of on) test(name, f.from);
  for (let i = 0; i < per; i++) test('plain', null);
  return { tests: n, testOf };
}
export const drawable = faults => Object.entries(FEATURES).filter(([n, f]) => faults.length ? faults.includes(n) : !f.fault)
  .flatMap(([n, f]) => Object.keys(f.changes).map(c => ({ feature: n, change: c })));
export const changeOf = ({ feature, change }) => FEATURES[feature].changes[change];
