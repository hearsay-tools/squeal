// The forms: how a test gets a value that stands in an env file. `set` writes the value.
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
export function write(w, p, text) { mkdirSync(dirname(join(w, p)), { recursive: true }); writeFileSync(join(w, p), text); }
const test = (value, before = '') => `import { expect, test } from 'vitest';\nimport { used } from '../src/used';\n${before}test('value', () => { expect(used).toBe(1); expect(${value}).toBe('good'); });\n`;
const config = (body, before = '') => `import { readFileSync } from 'node:fs';\nimport { defineConfig, loadEnv } from 'vite';\n${before}export default defineConfig(({ mode }) => {\n${body}\n});\n`;
const edit = (file, key, files) => ({ file, make(w) { for (const [p, t] of Object.entries(files)) write(w, p, t); }, set(w, v) { write(w, file, `${key}=${v}\n`); } });
/** `set` creates the file with the bad value, or takes it away again. A weaker file has the good one. */
const created = (file, weaker, key, files) => ({ file, make(w) { for (const [p, t] of Object.entries(files)) write(w, p, t); write(w, weaker, `${key}=good\n`); },
  set(w, v) { if (v === 'good') rmSync(join(w, file), { force: true }); else write(w, file, `${key}=${v}\n`); } });
/** `set` deletes the file with the good value. */
const deleted = (file, key, files) => ({ file, make(w) { for (const [p, t] of Object.entries(files)) write(w, p, t); },
  set(w, v) { if (v === 'good') write(w, file, `${key}=good\n`); else rmSync(join(w, file), { force: true }); } });

const T = 'tests/form.test.ts', C = 'vitest.config.ts';
const none = { [T]: test('import.meta.env.VITE_X') };
const given = { [T]: test('process.env.PLAIN_X'), [C]: config("  return { test: { env: loadEnv(mode, process.cwd(), '') } } as any;") };
const load = "  const env = loadEnv(mode, process.cwd(), '');\n";
export const FORMS = {
  '1-env': edit('.env', 'VITE_X', none),
  '1-env.test': edit('.env.test', 'VITE_X', none),
  '1-env.local': edit('.env.local', 'VITE_X', none),
  '1-env.test.local': edit('.env.test.local', 'VITE_X', none),
  '2-env': edit('.env', 'PLAIN_X', given),
  '2-env.test': edit('.env.test', 'PLAIN_X', given),
  '2-env.local': edit('.env.local', 'PLAIN_X', given),
  '2-env.test.local': edit('.env.test.local', 'PLAIN_X', given),
  '3-define': edit('.env.test', 'PLAIN_X', { [T]: test('__X__', 'declare const __X__: string;\n'), [C]: config(`${load}  return { define: { __X__: JSON.stringify(env.PLAIN_X) } };`) }),
  '3-plugin': edit('.env.test', 'PLAIN_X', { [T]: test('x', "// @ts-ignore\nimport x from 'virtual:x';\n"),
    [C]: config(`${load}  return { plugins: [given(env.PLAIN_X)] };`, "const given = (x: string) => ({ name: 'given', resolveId: (id: string) => id === 'virtual:x' ? '\\0virtual:x' : undefined, load: (id: string) => id === '\\0virtual:x' ? `export default ${JSON.stringify(x)};` : undefined });\n") }),
  '4-alias': { file: '.env.test', make(w) { write(w, T, test('value', "import { value } from 'picked';\n")); write(w, 'src/good.ts', "export const value = 'good';\n"); write(w, 'src/other.ts', "export const value = 'other';\n");
    write(w, C, config(`${load}  return { resolve: { alias: { picked: process.cwd() + '/src/' + env.PICK + '.ts' } } };`)); },
    set(w, v) { write(w, '.env.test', v === 'good' ? 'PICK=good\n' : `PICK=other\n# ${v}\n`); } },
  '5-read': edit('.env.test', 'PLAIN_X', { [T]: test('process.env.PLAIN_X'), [C]: config("  const text = readFileSync('.env.test', 'utf8');\n  return { test: { env: { PLAIN_X: /PLAIN_X=(.*)/.exec(text)![1] } } } as any;") }),
  '5-dotenv': edit('.env', 'PLAIN_X', { [T]: test('process.env.PLAIN_X'), [C]: config('  return {};', "import 'dotenv/config';\n") }),
  '6-1-create.local': created('.env.local', '.env', 'VITE_X', none),
  '6-1-create.test': created('.env.test', '.env', 'VITE_X', none),
  '6-1-delete.test': deleted('.env.test', 'VITE_X', none),
  '6-1-delete.local': deleted('.env.local', 'VITE_X', none),
  '6-2-create.local': created('.env.local', '.env', 'PLAIN_X', given),
  '6-2-create.test': created('.env.test', '.env', 'PLAIN_X', given),
  '6-2-delete.test': deleted('.env.test', 'PLAIN_X', given),
  '6-2-delete.local': deleted('.env.local', 'PLAIN_X', given),
  // Not asked for, for comparison: the read is in the test's own process.
  '7-setup-dotenv': edit('.env', 'PLAIN_X', { [T]: test('process.env.PLAIN_X'), 'tests/setup.ts': "import 'dotenv/config';\n", [C]: config("  return { test: { setupFiles: ['./tests/setup.ts'] } } as any;") }),
};
