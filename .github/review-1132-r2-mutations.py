import pathlib,subprocess,json,os,time
root=pathlib.Path(os.environ['GITHUB_WORKSPACE']);crates=root/'rust/crates';shard=int(os.environ.get('MUTATION_SHARD','0'))
engine=crates/'squeal-engine/src/assembly/edit_moves.rs'
engine.write_text(engine.read_text()+'''
#[cfg(test)]
mod review_r2 {
 use super::*;
 #[test]
 fn history_retains_eight_exact_spans_and_marks_the_dropped_sequence() {
  let mut m=Moves::default();let id=FileId{project:1,path:2};
  for rev in 1..=12 {m.open(id,rev);m.files.get_mut(&id).unwrap().closed=Some(rev);}
  let current=&m.files[&id];let prior=current.prior.as_ref().unwrap();
  assert_eq!(current.first,12);assert_eq!(current.last,12);
  assert_eq!(prior.spans.len(),8);assert_eq!(prior.dropped_through,3);
  assert_eq!(prior.spans,(4..=11).map(|rev|[rev,rev,rev]).collect::<Vec<_>>());
 }
 #[test]
 fn an_open_stretch_keeps_its_first_and_last_revisions_when_archived() {
  let mut m=Moves::default();let id=FileId{project:1,path:3};
  m.open(id,100);m.open(id,101);m.files.get_mut(&id).unwrap().closed=Some(1);m.open(id,102);
  assert_eq!(m.files[&id].prior.as_ref().unwrap().spans,vec![[100,101,1]]);
 }
}
''')
phases=crates/'squeal-cli/src/status_wait/phases.rs';s=phases.read_text();point=s.rfind('\n}')
s=s[:point]+'''
    #[test]
    fn review_r2_resolution_sequence_refuses_a_mixed_page_cut() {
        let all=inventory(1500);
        let got=collect(7,1500,|offset|{
            let rows=all.iter().skip(offset as usize).take(1024).cloned().collect::<Vec<_>>();
            Ok(object! {"observation"=>object!{"revision"=>7,"fileCount"=>1500,"editSeq"=>if offset==0 {1}else{2}},"withdrawals"=>2,"files"=>rows})
        });
        assert!(got.is_err());
    }
'''+s[point:];phases.write_text(s)
mutants=[
 ('upper-revision','squeal-cli/src/status_wait/edit.rs','if first > through || closed.is_some_and(|seq| seq <= self.seq) {','if closed.is_some_and(|seq| seq <= self.seq) {'),
 ('closed-sequence','squeal-cli/src/status_wait/edit.rs','closed.is_some_and(|seq| seq <= self.seq)','false'),
 ('group-lane','squeal-cli/src/status_wait/edit.rs','if !m.lane && m.pending {','if m.pending {'),
 ('whole-list','squeal-cli/src/status_wait/mod.rs','&& yes(&status["testFilesListed"])','&& true'),
 ('phase-gap','squeal-cli/src/status_wait/mod.rs','!phase_gap\n                    &&','true\n                    &&'),
 ('runner-retry','squeal-cli/src/status_wait/mod.rs','&& !yes(&obs["failedRetrying"])','&& true'),
 ('store-marker','squeal-cli/src/status_wait/mod.rs','checked && store.unchanged(&selected)','checked'),
 ('page-sequence','squeal-cli/src/status_wait/phases.rs','n(&obs["editSeq"])','0'),
 ('baseline-move','squeal-engine/src/assembly/plan.rs','!baseline && (moved || changed_selection) && (!changed.is_empty() || back)','(moved || changed_selection) && (!changed.is_empty() || back)'),
 ('inherited-move','squeal-engine/src/assembly/plan.rs','!by_edit && (edited || owed || self.scheduler.waits_unlisted(id))','false'),
 ('repair-archive','squeal-engine/src/assembly/edit_moves.rs','prior.spans.push([entry.first, entry.last, seq]);','let _ = seq;'),
 ('repair-cap','squeal-engine/src/assembly/edit_moves.rs','if prior.spans.len() == 8 {','if false {'),
 ('repair-drop-marker','squeal-engine/src/assembly/edit_moves.rs','prior.dropped_through = prior.spans.remove(0)[2];','prior.spans.remove(0); prior.dropped_through = 0;'),
 ('repair-drop-guard','squeal-cli/src/status_wait/edit.rs','} else if m.dropped_through > self.seq {','} else if false {'),
 ('repair-replay','squeal-cli/src/status_wait/edit.rs','prior.chain([(m.first, m.last, m.closed)])','[(m.first, m.last, m.closed)]'),
 ('repair-open','squeal-cli/src/status_wait/edit.rs','(first, last, Some(seq))','(first, last, None::<i64>)'),
 ('repair-serialize','squeal-daemon/src/service/output.rs','values.extend(prior.spans.iter().map(|span| Value::from(span.as_slice())));','values.extend(std::iter::empty::<Value>());'),
 ('repair-parse','squeal-cli/src/status_wait/phases.rs','iter().skip(6)','iter().skip(7)'),
 ('repair-seen','squeal-cli/src/status_wait/edit.rs','self.seen.entry(file.clone()).or_insert(first);','let _ = first;'),
]
commands=[
 ['cargo','test','--locked','-j','6','-p','squeal-cli','--test','cli','status_wait::edit::','--','--test-threads=1'],
 ['cargo','test','--locked','-j','6','-p','squeal-cli','--bin','squeal','status_wait::phases::tests::','--','--test-threads=1'],
 ['cargo','test','--locked','-j','6','-p','squeal-engine','--lib','review_r2::','--','--test-threads=1'],
]
def run(name):
 outputs=[];exits=[];t=time.monotonic()
 for command in commands:
  r=subprocess.run(['timeout','240',*command],cwd=root/'rust',capture_output=True,text=True);outputs.append(r.stdout+r.stderr);exits.append(r.returncode)
 (root/f'mutation-r2-{name}.log').write_text('\n'.join(outputs));combined='\n'.join(outputs)
 verdict='survived' if all(c==0 for c in exits) else 'killed' if 'test result: FAILED' in combined else 'unverified'
 print(json.dumps(dict(kind='mutation-r2',name=name,shard=shard,verdict=verdict,exits=exits,ms=round(1000*(time.monotonic()-t)),summaries=[l for l in combined.splitlines() if 'test result:' in l or ' ... FAILED' in l])),flush=True)
 return verdict
if run('unmutated')!='survived':raise SystemExit('independent guard test baseline failed')
for index,(name,file,old,new) in enumerate(mutants):
 if index%3!=shard:continue
 p=crates/file;original=p.read_text()
 if old not in original:raise RuntimeError('missing site '+name)
 p.write_text(original.replace(old,new))
 try:run(name)
 finally:p.write_text(original)
