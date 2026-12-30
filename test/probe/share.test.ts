import {appendFileSync} from 'node:fs';
import {it} from 'vitest';
import {WorktreePaths} from '../../src/core/fs/worktree-paths.js';
import {VitestAdapter} from '../../src/runners/vitest/adapter.js';
import {loadVitest} from '../../src/runners/vitest/load.js';
it('counts',{timeout:600000},async()=>{
  const root=process.env.PROJECT!;
  const ad=new VitestAdapter(new WorktreePaths(root as any),await loadVitest(root as any),()=>{});
  try{
    const files=await ad.testFiles();const all=await Promise.all(files.map(f=>ad.closure(f)));
    const own=all.filter(c=>c.ownWalk).map(c=>c.testFile.path).sort();
    appendFileSync(process.env.OUT!,JSON.stringify({side:process.env.SIDE,files:all.length,own:own.length})+'\n');
    appendFileSync(process.env.OUT!+'.'+process.env.SIDE,own.join('\n'));
  }finally{await ad.close()}
});
