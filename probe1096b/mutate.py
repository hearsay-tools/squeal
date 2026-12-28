import sys, subprocess as sp
from pathlib import Path

case=sys.argv[1].removeprefix("C")
def command(*args):
 r=sp.run(args,text=True,stdout=sp.PIPE,stderr=sp.STDOUT)
 print(r.stdout,flush=True)
 print('MUTATION',case,'exit',r.returncode,flush=True)
 return r.returncode

def edit(p,old,new):
 p=Path(p);s=p.read_text();assert old in s,(p,old);p.write_text(s.replace(old,new))

if case in ['agrees','reader','missing']:
 # Probe-only visibility lets the existing public outcomes fixture supply
 # the same independently validated paths as assembly/run.rs supplies.
 edit('rust/crates/squeal-engine/src/outcomes/selection.rs','pub(crate) loaded: Vec<PathId>','pub loaded: Vec<PathId>')
 test=r'''
#[test]
fn review_env_certificate_requires_hash_reader_and_presence() {
    for mode in ["matching", "wrong", "reader", "missing"] {
        let mut t = Tree::new(&format!("review-env-{mode}"));
        t.start(1);
        t.change("helper", "two");
        t.change("helper", "one");
        let p = t.ledger.paths().lookup(b"helper").unwrap();
        let Content::Present(hash) = t.ledger.hash(p) else { panic!() };
        let mut reply = pass();
        if mode != "missing" {
            reply = with(reply, "envLoaded", object! {"helper" => if mode == "wrong" { "wrong" } else {hash} });
        }
        if mode == "reader" {
            reply = with(reply, "observed", array![object! {
                "testFile" => file().json(), "paths" => array!["helper"],
                "packages" => array![], "rewritten" => array![], "modules" => array![], "directories" => array![]
            }]);
        }
        let b = t.settle(1, Completion::Report(&reply), |_| {
            let mut now = Current::local("key"); now.loaded.push(p); Some(now)
        });
        assert_eq!(b.files[0].decision,
            if mode == "matching" { Decision::Accepted } else { Decision::Unstable }, "{mode}");
    }
}
'''
 p=Path('rust/crates/squeal-engine/tests/outcomes.rs');p.write_text(p.read_text()+'\nuse squeal_json::{object,array};\nuse squeal_engine::revision::Content;\n'+test)
 args=['cargo','test','--locked','-j','4','-p','squeal-engine','--test','outcomes','review_env_certificate','--','--nocapture']
 # Cargo's cwd is rust, all edits above are relative to the repository.
 def run():
  r=sp.run(args,cwd='rust',text=True,stdout=sp.PIPE,stderr=sp.STDOUT);print(r.stdout,flush=True);return r.returncode
 control=run();print('CONTROL',case,control,flush=True)
 if control:sys.exit(1)
 if case=='agrees':
  edit('rust/crates/squeal-engine/src/outcomes/report.rs','Some(matches)','Some(true)')
 elif case=='reader':
  edit('rust/crates/squeal-engine/src/outcomes/report.rs','if let Some(row) = self.files.get(file)?.observed {','if false && let Some(row) = self.files.get(file)?.observed {')
 else:
  edit('rust/crates/squeal-engine/src/outcomes/mod.rs','reply.loaded(ledger, &s.file, p) == Some(true)','reply.loaded(ledger, &s.file, p) != Some(false)')
 result=run();print('MUTANT',case,result,flush=True);sys.exit(0 if result else 2)

args=['pnpm','exec','vitest','run','test/runners/vitest/env-loaded.test.ts']
if case=='active':
 p=Path('test/runners/vitest/review-env-errors.test.ts')
 p.write_text("""import {mkdtempSync,writeFileSync,chmodSync,rmSync} from 'node:fs';
import {join} from 'node:path';import {tmpdir} from 'node:os';import {it,expect} from 'vitest';
import {ConfigStamps} from '../../../src/runners/vitest/config-stamps.js';
import {WorktreePaths} from '../../../src/core/fs/worktree-paths.js';
it('review active env read error cannot be ignored after mode resolution',async()=>{
const root=mkdtempSync(join(tmpdir(),'review-denied-'));const f=join(root,'.env.test.local');writeFileSync(f,'X=1');chmodSync(f,0);
try {const stamps=await ConfigStamps.take(new WorktreePaths(root),[]);expect(await stamps.unsure([])).toEqual([]);await expect(stamps.unsure([],new Set([f as never]))).rejects.toThrow(/EACCES/);}
finally {chmodSync(f,0o600);rmSync(root,{recursive:true});}});
""")
 args=['pnpm','exec','vitest','run',str(p)]
control=command(*args)
print('CONTROL',case,control,flush=True)
if control:sys.exit(1)
if case=='after':
 edit('src/runners/vitest/config-stamps.ts','const at = previous ? this.takenAt : since;','const at = Date.now() + 5000;')
elif case=='reuse':
 edit('src/runners/vitest/config-stamps.ts','(!previous || previous.get(file) === before.hash)','true')
elif case=='active':
 edit('src/runners/vitest/config-stamps.ts','if (this.deferred.has(file)) throw this.deferred.get(file);','if (this.deferred.has(file)) continue;')
 # The production statement is inside a map callback, so continue is not
 # valid there. Ignoring the read error means this file looks unchanged.
 p=Path('src/runners/vitest/config-stamps.ts');p.write_text(p.read_text().replace('if (this.deferred.has(file)) continue;','if (this.deferred.has(file)) return false;'))
else:raise ValueError(case)
result=command(*args);print('MUTANT',case,result,flush=True);sys.exit(0 if result else 2)
