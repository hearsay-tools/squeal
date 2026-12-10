import { createVitest } from 'vitest/node' // the probe ran with an absolute import of a Squawk checkout's vitest 4.1.10;
import { relative, resolve } from 'node:path';
import { readFileSync } from 'node:fs';
const list = readFileSync(process.argv[2], 'utf8').split('\n').filter(Boolean);
const want = new Set(list.map(p => resolve(process.cwd(), p)));
const vitest = await createVitest('test', { watch: false, reporters: ['default'], ...(process.env.SHARD ? { shard: process.env.SHARD } : {}) });
const all = await vitest.globTestSpecifications();         // no filters: exact match below
const picked = all.filter(s => want.has(s.moduleId));
const found = new Set(picked.map(s => s.moduleId));
const missing = [...want].filter(p => !found.has(p));
console.error('picked', picked.map(s => `[${s.project.name}] ${relative(process.cwd(), s.moduleId)}`), 'missing', missing.length);
await vitest.standalone();
const res = await vitest.runTestSpecifications(picked, false);
await vitest.close();
const failed = res.testModules.filter(m => !m.ok()).length;
console.error('modules', res.testModules.length, 'failed', failed);
process.exit(failed || res.unhandledErrors.length || missing.length ? 1 : 0);
