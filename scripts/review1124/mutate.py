"""Change exactly one guard, run the focused original test, restore sources.
Surviving mutants are coverage evidence only. They are never product changes.
"""
import json
import os
from pathlib import Path
import subprocess as sp
import time

ROOT=Path(__file__).resolve().parents[2]
RUST=ROOT/'rust'
REC=RUST/'crates/squeal-daemon/src/writer/recovery.rs'
ROT=RUST/'crates/squeal-daemon/src/writer/recovery/rotate.rs'
DAILY=RUST/'crates/squeal-daemon/src/service/cleaner/daily.rs'
START=RUST/'crates/squeal-cli/src/lifecycle/start.rs'
OUT=Path('/tmp/review1124-mutations')
CARGO=str(Path.home()/'.cargo/bin/cargo')

def run(name, args):
    t=time.monotonic()
    try:
        p=sp.run([CARGO]+args,cwd=RUST,stdout=sp.PIPE,stderr=sp.STDOUT,text=True,timeout=600)
        raw=p.stdout;code=p.returncode
    except sp.TimeoutExpired as e:
        raw=str(e.stdout);code='timeout'
    (OUT/(name+'.log')).write_text(raw)
    return {'code':code,'seconds':round(time.monotonic()-t,3),'tail':raw[-2400:]}

def cli(test):return ['test','--locked','-j','6','-p','squeal-cli','--test','cli','--',f'lifecycle::damaged::{test}','--exact','--nocapture','--test-threads=1']
def unit(test):return ['test','--locked','-j','6','-p','squeal-daemon','--features','dev-harness','--lib','--',test,'--exact','--nocapture','--test-threads=1']

mutants=[
 ('short-page',REC,'1..512 => return Some(Fault::open("truncated database header page".into())),','1..512 => return None,',cli('a_start_preserves_the_damaged_stores_and_their_sidecars')),
 ('corruption-codes',REC,'Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)','Some(ErrorCode::DatabaseBusy)',cli('a_zeroed_meta_page_is_a_failed_open_without_a_full_check')),
 ('all-stores',REC,'for kind in StoreKind::ALL {','for kind in [StoreKind::Main] {',cli('a_start_preserves_the_damaged_stores_and_their_sidecars')),
 ('clone-and-stable-locks',REC,'let _locks = recovery_locks(layout.common_dir()).map_err(|e| {\n        io::Error::other(format!("could not lock the clone for store recovery: {e}"))\n    })?;','let _locks = ();',cli('a_stable_owner_or_another_recovery_keeps_the_files_in_place')),
 ('sqlite-file-lock',ROT,'fcntl_lock(&held, FlockOperation::NonBlockingLockExclusive)\n        .map_err(|e| io::Error::other(format!("cannot lock damaged database: {e}")))?;','// mutation: omitted file lock',cli('a_stable_full_check_mark_recovers_a_damaged_index_but_not_while_an_idle_reader_owns_the_wal')),
 ('supported-version',ROT,'supported(&held)?;','// mutation: version guard omitted',cli('a_newer_store_is_not_recovered_even_when_sqlite_says_notadb')),
 ('mark-inode',REC,'named["ino"].as_i64()? != i64::try_from(current.ino()).ok()?','false',cli('a_missing_wal_and_a_mark_for_a_previous_file_are_not_damage')),
 ('sidecars',ROT,'["-journal", "-shm", "-wal", ".check-failed"]','["-journal", ".check-failed"]',cli('a_start_preserves_the_damaged_stores_and_their_sidecars')),
 ('atomic-exchange',ROT,'&path, RenameFlags::EXCHANGE','&path, RenameFlags::NOREPLACE',cli('a_start_preserves_the_damaged_stores_and_their_sidecars')),
 ('start-before-read',START,'squeal_daemon::writer::recovery::before_start(&repo.root)?;','// mutation: recovery postponed until daemon',cli('a_start_preserves_the_damaged_stores_and_their_sidecars')),
 ('day-and-holder',DAILY,'if !orphan && last.is_some_and(|t| (0..DAY).contains(&at.saturating_sub(t))) {','if false {',unit('service::cleaner::daily::tests::one_claim_per_clone_across_starts_but_not_for_a_dead_process')),
 ('progress-cancellation',DAILY,'db.progress_handler(1000, Some(halt))?;','// mutation: no progress cancellation',unit('service::cleaner::daily::tests::interruption_during_the_sqlite_walk_is_not_a_fault_and_leaves_no_reader')),
 ('daily-corruption-codes',DAILY,'Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)','Some(ErrorCode::DatabaseBusy)',cli('a_daily_check_marks_a_bad_index_and_stops_before_the_next_start_recovers_it')),
 ('daily-mark',DAILY,'let marked = recovery::mark(scratch, at, &message);','let marked: io::Result<()> = Ok(());',cli('a_daily_check_marks_a_bad_index_and_stops_before_the_next_start_recovers_it')),
]

def emit(**row):print(json.dumps(row,sort_keys=True),flush=True)
base_cli=run('control-cli',['test','--locked','-j','6','-p','squeal-cli','--test','cli','--','lifecycle::damaged::','--test-threads=1'])
base_unit=run('control-daily',['test','--locked','-j','6','-p','squeal-daemon','--features','dev-harness','--lib','--','service::cleaner::daily::tests::','--test-threads=1'])
emit(part='D-control',cli=base_cli,unit=base_unit)
for name,path,old,new,args in mutants:
    text=path.read_text()
    if old not in text:
        emit(part='D',name=name,status='invalid-mutation',error='pattern missing');continue
    try:
        path.write_text(text.replace(old,new,1))
        result=run(name,args)
        if result['code']=='timeout':status='timeout'
        elif 'error[E' in result['tail'] or 'could not compile' in result['tail']:status='invalid-mutation'
        elif result['code']==0 and '1 passed' in result['tail']:status='survived'
        elif 'test result: FAILED' in result['tail']:status='killed'
        else:status='unverified'
        emit(part='D',name=name,status=status,result=result)
    finally:path.write_text(text)
