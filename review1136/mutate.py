import pathlib,subprocess,json,sys
root=pathlib.Path('.');report=root/'rust/crates/squeal-engine/src/outcomes/report.rs';retry=root/'rust/crates/squeal-scheduler/src/repeated.rs';rest=root/'rust/crates/squeal-scheduler/src/rest.rs'
original={p:p.read_text() for p in (report,retry,rest)}
mutants=[('completed_end',report,'self.end == End::Completed\n            && evidence','true\n            && evidence'),('file_completed',report,'evidence.is_some_and(|e| e.completed)','true'),('memory_pressure',report,'!words.starved\n            && words','true\n            && words'),('lost_run',report,'words.loss.is_none()','true'),('outside_folder',report,'rest.outside.is_empty()','true'),('timed_rest',report,'matches!(rest.next, Next::At(_))','true'),('same_key',rest,'if self.work.key == old.work.key {','if true {'),('same_cause_first',retry,'(Self::First(before), Some(now)) if before == now','(Self::First(before), Some(now)) if true'),('same_cause_second',retry,'(Self::Hours(before, hours), Some(now)) if before == now','(Self::Hours(before, hours), Some(now)) if true')]
rows=[]
for name,path,before,after in mutants:
 for p,s in original.items():p.write_text(s)
 text=path.read_text();assert before in text,(name,before);path.write_text(text.replace(before,after))
 report.write_text(report.read_text()+'\n#[cfg(test)] mod review_1136 { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../review1136/guards.rs")); }\n')
 tests=[('author_guards',['cargo','test','--locked','-j','6','-p','squeal-engine','--lib','--','outcomes::report::repeated']),('author_outcomes',['cargo','test','--locked','-j','6','-p','squeal-engine','--test','outcomes']),('author_scheduler',['cargo','test','--locked','-j','6','-p','squeal-scheduler','--test','repeated']),('independent_guards',['cargo','test','--locked','-j','6','-p','squeal-engine','--lib','--','review_guards','--nocapture'])]
 row={'mutant':name,'results':{}}
 for label,cmd in tests:
  p=subprocess.run(cmd,cwd=root/'rust',capture_output=True,text=True)
  pathlib.Path(f'mutation-{name}-{label}.log').write_text(p.stdout+p.stderr)
  row['results'][label]=p.returncode
 print('MUTANT_ROW '+json.dumps(row),flush=True);rows.append(row)
pathlib.Path('mutations.json').write_text(json.dumps(rows,indent=2))
for p,s in original.items():p.write_text(s)
