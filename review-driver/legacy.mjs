import { registerHooks } from 'node:module';
import assert from 'node:assert/strict';
registerHooks({resolve(specifier,ctx,next){
  if (specifier.startsWith('.') && specifier.endsWith('.js')) specifier = specifier.slice(0,-3) + '.ts';
  return next(specifier,ctx);
}});
const {ensureGitTree, localGitState, remoteGitState} = await import('../stable/src/core/runner-host/remote/providers/bootstrap/git-tree.ts');
const {BOOTSTRAP_DEADLINES: opts} = await import('../stable/src/core/runner-host/remote/providers/bootstrap/timing.ts');
const t = {destination:'fixture', ssh: process.env.TMPDIR+'/driver/transport'};
const tree=process.env.TREE;
const expected = await localGitState(process.cwd());
assert.ok(expected);
const sent=await ensureGitTree(t,tree,process.cwd(),opts);
console.log('stable', sent);
assert.deepEqual(sent.state,expected);
assert.deepEqual(await remoteGitState(t,tree,opts),expected);
