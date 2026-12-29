#!/usr/bin/env python3
"""Independent line254 C, one isolated source mutant per runner job.
A red proof needs a green base, at least one test, and an assertion failure.
The script restores every edited source even on errors. No compiler error is
reported as a killed mutant. --list is a JSON workflow matrix manifest.
"""
import argparse, json, os, pathlib, re, subprocess, time
P=pathlib.Path
BASE='e3073d45ef193b32e155e87f90d40dd494e4b24b'
def mutation(name,file,old,new,package,filter,source,kind='lib',ignored=False):
    args=['cargo','test','--locked','-p',package]
    if kind=='lib':args+=['--lib']
    else:args+=['--test',kind]
    if package=='squeal-daemon':args+=['--features','dev-harness']
    args += [filter,'--','--nocapture','--test-threads=1']
    if ignored:args+=['--ignored']
    return dict(name=name,file='rust/crates/'+file,old=old,new=new,command=args,source=source)
M=[
mutation('writer-rechecks-protected','squeal-ci/src/transfer/lists.rs',
'if !self.0.is_empty() && before != now {','if false && !self.0.is_empty() && before != now {',
'squeal-ci','a_run_committed_between_snapshot_and_import_stays_protected','95899fdd6b',kind='ci'),
mutation('writer-rechecks-map','squeal-ci/src/transfer/lists.rs',
'if &raw(db, key)? != old {','if false && &raw(db, key)? != old {',
'squeal-ci','a_changed_map_declines_the_whole_plan_before_placing_any_rows','95899fdd6b',kind='ci'),
mutation('bounded-unpack','squeal-ci/src/codec/bundle.rs',
'match super::gunzip_limited(bytes, limit) {','match super::gunzip(bytes) {',
'squeal-ci','a_shared_bundle_explains_a_limit_across_gzip_members_before_parsing','8d204224fd'),
mutation('refused-export-inventory-wait','squeal-cli/tests/status_wait/imported/shared/acceptance.rs',
'        r.has_none("refused");\n','',
'squeal-cli','a_failure_a_carry_or_the_wrong_commit_never_reach_the_store','c0a76098b6',kind='cli'),
mutation('sqlite-import-code-preserved','squeal-daemon/src/registration/shared/take.rs',
'Ok(error) => *error,','Ok(error) => rusqlite::Error::ToSqlConversionFailure(io::Error::other(error.to_string()).into()),',
'squeal-daemon','a_busy_import_is_still_lock_contention','c967e6cf67'),
mutation('sqlite-kept-selection-propagates','squeal-daemon/src/registration/drive/kept/narrow.rs',
'Ok(sql) => Err(sql),','Ok(sql) => Ok(Err(io::Error::other(sql.to_string()))),',
'squeal-daemon','a_kept_selection_marks_damage_first_seen_reading_imports','e3073d45ef'),
mutation('merged-adoption-settles-queue','squeal-daemon/src/results/dormant.rs',
'            settle.execute(params![wt, f.project, f.path, key, revision])?;','            let _ = &mut settle;',
'squeal-daemon','adoption_pays_the_exact_queue_only','merge e0fa41f532'),
mutation('merged-adoption-touch','squeal-daemon/src/results/dormant.rs',
'        touch.execute(params![at, key, p.run_id, before])?;','        let _ = (&mut touch, before);',
'squeal-daemon','ten_adoptions_touch_each_result_once_after_the_hour_and_only_on_a_hit','merge e0fa41f532'),
mutation('merged-adoption-import-origin','squeal-daemon/src/results/dormant.rs',
'        } else if imported::id(&p.run_id).is_some() {\n            None\n        } else {','        } else if imported::id(&p.run_id).is_some() {\n            Some("inherited")\n        } else {',
'squeal-daemon','a_shared_pass_and_an_import_must_still_have_their_evidence','merge e0fa41f532'),
mutation('merged-claim-wait-published','squeal-daemon/src/registration/drive.rs',
'                driver.claim_wait.tick(&self.pool, j.engine_mut());','                // mutation: omitted sibling wait publication',
'squeal-daemon','status_gets_the_wait_only_for_the_queued_key_and_ps_gets_one_count','merge e0fa41f532',kind='registration_hosted',ignored=True),
mutation('reader-retries-displaced-plan','squeal-daemon/src/registration/shared/choose.rs',
'                look.next = Some(Instant::now() + input.every);','                look.next = None;',
'squeal-cli','looks_again_when_ci_publishes_late','95899fdd6b',kind='cli'),
mutation('merged-adoption-tentative-queue','squeal-daemon/src/results/dormant.rs',
'            && !tentative\n','            // mutation: old join accepted tentative evidence\n',
'squeal-daemon','provisional_or_unconfirmed_answers_leave_the_queue_alone','merge e0fa41f532'),
]

def call(args,root,env,path):
    start=time.monotonic()
    try:
        r=subprocess.run(args,cwd=root/'rust',env=env,text=True,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=420)
        path.write_text(r.stdout)
        ran=[int(n) for n in re.findall(r'running (\d+) tests?',r.stdout)]
        return {'code':r.returncode,'seconds':round(time.monotonic()-start,3),'tests':sum(ran),'test_failure':'test result: FAILED' in r.stdout,'compile_error':bool(re.search(r'^error(?:\[E\d+\])?:',r.stdout,re.M)),'log':path.name}
    except subprocess.TimeoutExpired as e:
        text=e.stdout or b'';path.write_bytes(text.encode() if isinstance(text,str) else text)
        return {'code':'timeout','seconds':round(time.monotonic()-start,3),'tests':0,'test_failure':False,'compile_error':False,'log':path.name}

def main():
    p=argparse.ArgumentParser();p.add_argument('--list',action='store_true');p.add_argument('--case',type=int);p.add_argument('--root',type=P);p.add_argument('--out',type=P);p.add_argument('--bundles',type=P);a=p.parse_args()
    if a.list:print(json.dumps({'include':[{'case':i,'name':m['name']} for i,m in enumerate(M)]}));return
    m=M[a.case];a.out.mkdir(parents=True,exist_ok=True);root=a.root.resolve();env=os.environ.copy();env['GIT_NO_REPLACE_OBJECTS']='1';env['TMPDIR']=os.environ['TMPDIR']
    env['SQUEAL_NODE']=env.get('SQUEAL_NODE') or subprocess.check_output(['which','node'],text=True).strip();env['SQUEAL_PEER_NODE']=env.get('SQUEAL_PEER_NODE',env['SQUEAL_NODE'])
    if a.bundles:env['SQUEAL_BIN']=str(a.bundles.resolve()/'head/bin/squeal')
    row={'case':a.case,'name':m['name'],'source':m['source'],'command':m['command'],'base':BASE,'status':'unverified'}
    originals={}
    try:
        sha=subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,env=env,text=True).strip();row['actual_commit']=sha
        if sha!=BASE:raise RuntimeError('source is not the pinned candidate')
        # Harness-only relocation, identical for green base and mutant. No test
        # fixture may hardcode /tmp while this review requires its own TMPDIR.
        relocated=[]
        for f in (root/'rust/crates').rglob('*.rs'):
            text=f.read_text()
            if 'tempfile::tempdir_in("/tmp")' in text:
                originals[f]=text;f.write_text(text.replace('tempfile::tempdir_in("/tmp")','tempfile::tempdir_in(std::env::temp_dir())'));relocated.append(str(f.relative_to(root)))
        row['fixture_relocations']=relocated
        row['baseline']=call(m['command'],root,env,a.out/'baseline.log')
        if row['baseline']['code']!=0 or row['baseline']['tests']==0:
            row['status']='unverified-baseline';return
        f=root/m['file'];text=f.read_text();originals.setdefault(f,text)
        if text.count(m['old'])!=1:raise RuntimeError(('mutation location not unique',m['file'],text.count(m['old'])))
        f.write_text(text.replace(m['old'],m['new'],1))
        row['mutation']={'file':m['file'],'old':m['old'],'new':m['new']}
        row['mutant']=call(m['command'],root,env,a.out/'mutant.log')
        red=row['mutant']
        if red['compile_error']:row['status']='unverified-compile'
        elif red['code']=='timeout':row['status']='unverified-timeout'
        elif red['code']!=0 and red['test_failure'] and red['tests']>0:row['status']='killed'
        elif red['code']==0 and red['tests']>0:row['status']='survived'
        else:row['status']='unverified-no-assertion'
    except Exception as e:row['error']=repr(e);row['status']='harness-error'
    finally:
        for f,text in originals.items():f.write_text(text)
        (a.out/'row.json').write_text(json.dumps(row,indent=2));print(json.dumps(row),flush=True)
if __name__=='__main__':main()
