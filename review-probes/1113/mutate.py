#!/usr/bin/env python3
# Run from the review worktree; restore every mutated file even on failure.
import pathlib,subprocess,os,time,json,sys
root=pathlib.Path.cwd()
evidence=root/'probe-output'
evidence.mkdir(exist_ok=True)
replay=root/'rust/crates/squeal-daemon/src/inventory/replay.rs'
transaction=root/'rust/crates/squeal-daemon/src/writer/transaction.rs'
epoch=root/'rust/crates/squeal-daemon/src/test_news/cache.rs'

def wait_load():
    while float(pathlib.Path('/proc/loadavg').read_text().split()[0])>=12:time.sleep(10)

def run(name,files,test):
    if len(sys.argv)>1 and sys.argv[1]!=name:return
    originals={p:p.read_text() for p in files}
    try:
        for p,(old,new) in files.items():
            assert originals[p].count(old)==1,(name,p,originals[p].count(old))
            p.write_text(originals[p].replace(old,new))
        if not os.environ.get("GITHUB_ACTIONS"):wait_load()
        argv=['cargo','+1.100.1','test','--manifest-path','rust/Cargo.toml','--locked','-j','6','-p','squeal-daemon','--features','dev-harness','--lib',test,'--','--nocapture','--test-threads=1']
        with (evidence/f'mutation-{name}.log').open('w') as log:
            r=subprocess.run(argv,stdout=log,stderr=subprocess.STDOUT)
        content=(evidence/f'mutation-{name}.log').read_text()
        print(content,flush=True)
        print(json.dumps({'mutation':name,'exit':r.returncode,'test':test,'compiled':'could not compile' not in content,'failed_rows':[x for x in content.splitlines() if 'test result:' in x]}),flush=True)
    finally:
        for p,s in originals.items():p.write_text(s)

# Move history publication before COMMIT, keeping the data_version sample
# after COMMIT so an unrelated observer reset cannot kill this mutant.
precommit_old = """        let mut state = self.observer.lock().unwrap();
        db.execute_batch("COMMIT")?;
        if prior.is_some() && matches!(effect, Effect::Unchanged) {
            return Ok(());
        }
        let (observer, last, epoch) = &mut *state;
        *last = data_version(observer);
        if last.is_none()
            || version.is_none()
            || data_version(db) != version
            || !prior.as_ref().is_some_and(|p| Arc::ptr_eq(p, epoch))
        {
            *epoch = Arc::default();
        } else {
            *epoch = Arc::new(epoch.successor(root, effect));
        }
        Ok(())"""
precommit_new = """        let mut state = self.observer.lock().unwrap();
        if prior.is_some() && matches!(effect, Effect::Unchanged) {
            db.execute_batch("COMMIT")?;
            return Ok(());
        }
        let matched = prior.as_ref().is_some_and(|p| Arc::ptr_eq(p, &state.2));
        state.2 = Arc::new(state.2.successor(root, effect));
        db.execute_batch("COMMIT")?;
        let (observer, last, epoch) = &mut *state;
        *last = data_version(observer);
        if last.is_none() || version.is_none() || data_version(db) != version || !matched {
            *epoch = Arc::default();
        }
        Ok(())"""
run('precommit-step',{transaction:(precommit_old,precommit_new)},'journal::tests::replay::')
run('gap',{replay:('if step.before != stamp {','if false && step.before != stamp {')},'inventory::tests::replay::expired_missing_large_and_nonmonotone_steps_cannot_be_replayed')
run('foreign',{transaction:('if *last != version {','if false && *last != version {')},'journal::tests::replay::a_foreign_write_breaks_replay_even_without_a_growth_stamp')
run('kept-writes-union',{transaction:('inputs == crate::inventory::replay::digest(&tx)?,','true,')},'journal::tests::replay::the_declared_effect_is_checked_before_commit')
run('rollback',{transaction:('f.invalidate();\n            }\n            crate::inventory::witness::clear();','// mutation: keep epoch on rollback\n            }\n            crate::inventory::witness::clear();')},'journal::tests::replay::rollback_and_unknown_writes_require_a_full_read_before_following_again')
run('bound',{replay:('next.steps.remove(0);','// mutation: never evict')},'inventory::tests::replay::expired_missing_large_and_nonmonotone_steps_cannot_be_replayed')
