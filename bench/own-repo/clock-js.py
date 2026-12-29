"""Insert fixed-label phase timestamps in disposable copies, never the build artifacts."""
from pathlib import Path
import sys
p=Path(sys.argv[1]); stable=sys.argv[2]=='stable'; text=p.read_text()
# Identical instrumentation at the adapter on both sides. A WeakSet identifies
# reuse of that exact instance, even when a host serves multiple sessions.
text+='''
function ownClock(kind,count=0){
  const fs = process.getBuiltinModule('node:fs');
  if(kind==='vitest_done' && count>4 && fs.existsSync('/tmp/own-late')){
    fs.unlinkSync('/tmp/own-late');
    ownClock('pause_begin');
    Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,2900);
    ownClock('pause_end');
  }
  process.getBuiltinModule('node:fs').appendFileSync('/tmp/own-clocks', `${Date.now()} ${kind} ${count}\\n`);
}
function ownVitest(v,n){
  ownClock('vitest',n);
  ownVitest.used ??= new WeakSet();
  ownClock(ownVitest.used.has(v)?'reuse':'first',n);
  ownVitest.used.add(v);
}
'''
def tag(anchor,key,count='0',after=False):
 global text
 assert text.count(anchor)==1,(key,text.count(anchor))
 line=f'\nownClock("{key}",{count});\n'; text=text.replace(anchor,anchor+line if after else line+anchor)
tag('await vitest.standalone();','standalone',after=True)
tag('moduleQueued(module2) {','queued',after=True)
tag('moduleEnd(module2) {','module',after=True)
tag('collector.cancelRequested = true;','aborting')
tag('const run8 = vitest.runTestSpecifications(' if stable else 'const run4 = vitest.runTestSpecifications(','before_vitest')
text=text.replace('ownClock("before_vitest",0);','ownVitest(vitest,specs.length);')
snippet='vitest.runTestSpecifications([...specs]).then(\n    () => ({ end:'; assert text.count(snippet)==1
text=text.replace(snippet,'vitest.runTestSpecifications([...specs]).then(\n    () => (ownClock("vitest_done",specs.length), { end:')
if stable:
 what='this.debouncer.push(hints.map((h) => h.path));'; assert text.count(what)==1
 text=text.replace(what,"if(hints.some(h=>/(?:lookup|pnpm\\.test|parts|output)\\.ts$/.test(h.path))) ownClock('event');\n"+what)
 tag('onDebounced(paths) {','debounced',after=True)
 tag('await this.options.onBatch(batch);','stage','batch.paths.length')
 tag('async function reconcileBatch(context2, ledger, batch) {','tree',after=True)
 tag('const revision = commitBatch(diff, keys.cache, {','observed')
 tag('const content = rekeyContent(context2, ledger, revision);','key')
 tag('return { revision, content };','keyed')
 tag('const part2 = await fetchRunnerPart(','refine')
 tag('await applyRefinement(this.host, context2, ledger, part2, refined, (stale3) => {','refine_apply')
 tag('ledger.commit(refined === null ? {} : { refined });','published',after=True)
 tag('tier.cancel?.abort(decision);','cut','tier.files.length')
 tag('const files7 = picked.flatMap((p) => startable(ledger, p, at2));','launch','picked.length')
 tag('return await context2.runner.run(\n      tier.files.map','request','tier.files.length')
 tag('const record2 = await this.#records.record(tier, ran, installStamp, slow, held4);','free','tier.files.length')
 tag('endTier(context2, ledger, tier);\n  const remoteUnmade2','judge','tier.files.length')
 tag('store.runs.finish(tier.runId, report4.end, context2.now());','result','tier.files.length')
 tag('return [.../* @__PURE__ */ new Set([...changedOnDisk2, ...observed3.changed])];','saved','tier.files.length')
p.write_text(text)
