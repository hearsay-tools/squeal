"""Targeted mutants of both adoption and exact-rejected-run repairs."""
import pathlib,subprocess,time
root=pathlib.Path('rust');dormant=root/'crates/squeal-daemon/src/results/dormant.rs';claims=root/'crates/squeal-scheduler/src/claims.rs'
cases=[
 ('adopt-queue',dormant,'if queued == Some(true)','if false'),
 ('adopt-tentative',dormant,'&& !tentative','&& true'),
 ('adopt-empty-key',dormant,'&& !key.is_empty()','&& true'),
 ('adopt-file-check',dormant,'&& k.states.iter().any(|s| s.check == Check::File)','&& true'),
 ('adopt-unknown',dormant,'s.outcome != Outcome::Unknown && (ours || s.outcome != Outcome::Fail)','(ours || s.outcome != Outcome::Fail)'),
 ('adopt-peer-fail',dormant,'(ours || s.outcome != Outcome::Fail)','true'),
 ('adopt-key',dormant,"AND key=? AND revision=? AND pending='queued'","AND (? IS NOT NULL) AND revision=? AND pending='queued'"),
 ('adopt-revision',dormant,"AND key=? AND revision=? AND pending='queued'","AND key=? AND (? IS NOT NULL) AND pending='queued'"),
 ('reject-key',claims,'&& e.shares(key)\n        {\n            e.claim.checked = Some(run);','&& true\n        {\n            e.claim.checked = Some(run);'),
 ('reject-phase',claims,'&& e.phase == Phase::Queued\n            && e.shares(key)\n        {\n            e.claim.checked = Some(run);','&& true\n            && e.shares(key)\n        {\n            e.claim.checked = Some(run);'),
 ('reject-record',claims,'e.claim.checked = Some(run);','e.claim.checked = None;'),
]
def test(label,path):
    cmd=['cargo','test','--locked','-j','6','-p']
    if path==dormant:cmd+=['squeal-daemon','--features','dev-harness','--lib','results::inventory::tests::adopt::']
    else:cmd+=['squeal-scheduler','--test','review_rejected']
    cmd+=['--','--nocapture','--test-threads=1']
    at=time.monotonic();p=subprocess.run(cmd,cwd=root,capture_output=True,text=True,timeout=240);text=p.stdout+p.stderr
    state='compile-error' if 'could not compile' in text else ('survived' if p.returncode==0 else 'killed')
    print(f'RAW_R3_MUTATION guard={label} state={state} exit={p.returncode} elapsed_ms={int((time.monotonic()-at)*1000)}',flush=True)
    print('\n'.join(text.splitlines()[-12:]),flush=True)
    if state=='compile-error':print('\n'.join(l for l in text.splitlines() if 'error' in l),flush=True)
    return state
assert test('baseline-adopt',dormant)=='survived'
assert test('baseline-reject',claims)=='survived'
for name,path,old,new in cases:
    original=path.read_text();assert old in original,(name,old)
    try:path.write_text(original.replace(old,new,1));test(name,path)
    finally:path.write_text(original)
