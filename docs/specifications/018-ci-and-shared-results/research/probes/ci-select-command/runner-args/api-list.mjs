import { createVitest } from 'vitest/node' // the probe ran with an absolute import of a Squawk checkout's vitest 4.1.10;
import { resolve } from 'node:path';
import { readFileSync } from 'node:fs';
const t0 = performance.now();
const want = new Set(readFileSync(process.argv[2], 'utf8').split('\n').filter(Boolean).map(p => resolve(p)));
const vitest = await createVitest('test', { watch: false });
const picked = (await vitest.globTestSpecifications()).filter(s => want.has(s.moduleId));
console.log('picked', picked.length, 'ms', Math.round(performance.now() - t0));
await vitest.close();
