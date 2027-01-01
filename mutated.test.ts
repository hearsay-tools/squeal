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
  try { const r=await compare(edited(`src/runners/observe/${file}`,from,to),cases); console.log('MISSED',r.cases); }
  catch(e) {console.log('DETECTED', name, String(e).slice(0,1600)); expect(String(e)).toContain(expected); return;}
  throw Error('missed '+name);
},SLOW.timeout);
