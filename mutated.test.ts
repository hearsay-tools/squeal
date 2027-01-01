import { failures } from "./verdict.js";
import { it, expect } from 'vitest';
import { comparisons, edited, SLOW } from './self-test.js';
import { OBSERVED_WRITTEN } from './cases/observe/written.js';
const {compare} = comparisons();
const cases=OBSERVED_WRITTEN.filter(c=>c.name.startsWith('a written file read with options'));
it.each([
  ['read','recorder.cjs','encoding = own.encoding?.value ?? null;', 'encoding = options.encoding = "hex";', '6869'],
  ['proxy','fs.cjs','} catch {\n      // never the test\'s failure\n    }\n  };\n  for (const target of [fs, fs.promises])', '} catch { throw new RangeError("wrong proxy error"); }\n  };\n  for (const target of [fs, fs.promises])', 'wrong proxy error']
])('mutation %s', async (name,file,from,to,expected)=>{
  expect(cases).toHaveLength(1);
  const r=await compare(edited(`src/runners/observe/${file}`,from,to),cases);
  const c=r.cases[0];console.log('DETECTED',name,c.outputsEqual,c.candidate.error?.slice(0,1200),failures(r,'original').map(s=>s.slice(0,220)));
  expect(c.baseline.error).toBeUndefined();expect(c.candidate.error).toContain(expected);
  expect(c.outputsEqual).toBe(false);expect(failures(r,'original').some(f=>f.includes(c.name))).toBe(true);
},SLOW.timeout);
