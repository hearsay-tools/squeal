import os,subprocess as sp,time
from pathlib import Path
os.environ['GIT_NO_REPLACE_OBJECTS']='1'
p=Path('rust/crates/squeal-daemon/src/results/upgrade.rs');original=p.read_text()
def run(name,source):
 p.write_text(source)
 command=['cargo','test','--locked','-j','4','-p','squeal-daemon','--features','dev-harness','--lib','results::inventory::tests::upgrade','--','--nocapture','--test-threads=1']
 print('MUTATION',name,command,flush=True)
 try:
  r=sp.run(command,cwd='rust',timeout=300);print('MUTATION_RESULT',name,r.returncode,'GREEN_GAP' if r.returncode==0 else 'RED_INSPECT_LOG',flush=True)
 finally:p.write_text(original)
try:
 run('control',original)
 # This moves the durable marker before the transaction that removes results.
 # Existing transaction-unit tests do not exercise startup and may miss it.
 needle='    Request::new(Job::new("upgrade", Priority::Ledger, move |tx| {'
 replacement='    Request::new(Job::new("early-mark", Priority::Ledger, move |tx| { tx.execute("INSERT OR IGNORE INTO meta(key,value) VALUES (?, \'1\')", [MARK])?; Ok(()) })).wait(writer)?;\n'+needle
 assert needle in original;run('mark-outside-transaction',original.replace(needle,replacement))
 run('scope-always-false',original.replace('!(configured || used_remote(tx)?)','!{ let _ = configured; false }'))
 needle='    if s.meta(MARK)?.is_some() {';assert needle in original
 run('pending-upgrade-always-false',original.replace(needle,'    if true || s.meta(MARK)?.is_some() {'))
 needle='    let mut evidence = history::Evidence::new(tx)?;';assert needle in original
 # Removing Rust observations causes failures to become new again.
 run('known-failure-treated-as-new',original.replace(needle,'    tx.execute("DELETE FROM known_states WHERE check_id IN (SELECT id FROM checks WHERE kind IN (\'test\',\'file\'))", [])?;\n'+needle))
finally:p.write_text(original)
