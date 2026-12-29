"""One independent source mutation per named guard; raw author-test verdicts."""
import pathlib, subprocess, json, os, shutil, time
root=pathlib.Path(os.environ['GITHUB_WORKSPACE'])
mutations=[
 ('upper-revision','squeal-cli/src/status_wait/edit.rs','if m.first > through || m.closed.is_some_and(|seq| seq <= self.seq) {','if m.closed.is_some_and(|seq| seq <= self.seq) {'),
 ('closed-sequence','squeal-cli/src/status_wait/edit.rs','m.closed.is_some_and(|seq| seq <= self.seq)','false'),
 ('group-lane','squeal-cli/src/status_wait/edit.rs','if !m.lane && m.pending {','if m.pending {'),
 ('pending-count','squeal-cli/src/status_wait/edit.rs','pending += 1;','pending += 0;'),
 ('whole-list','squeal-cli/src/status_wait/mod.rs','&& yes(&status["testFilesListed"])','&& true'),
 ('phase-gap','squeal-cli/src/status_wait/mod.rs','!phase_gap\n                    &&','true\n                    &&'),
 ('runner-retry','squeal-cli/src/status_wait/mod.rs','&& !yes(&obs["failedRetrying"])','&& true'),
 ('store-marker','squeal-cli/src/status_wait/mod.rs','checked && store.unchanged(&selected)','checked'),
 ('page-sequence','squeal-cli/src/status_wait/phases.rs','n(&obs["editSeq"])','0'),
 ('baseline-move','squeal-engine/src/assembly/plan.rs','!baseline && (moved || changed_selection) && (!changed.is_empty() || back)','(moved || changed_selection) && (!changed.is_empty() || back)'),
 ('inherited-move','squeal-engine/src/assembly/plan.rs','!by_edit && (edited || owed || self.scheduler.waits_unlisted(id))','false'),
 ('resolution','squeal-engine/src/assembly/edit_moves.rs','entry.closed = Some(self.seq);','entry.closed = None;'),
]
for name,file,old,new in mutations:
 p=root/'rust/crates'/file; original=p.read_text()
 if old not in original: raise RuntimeError(f'missing mutant site: {name}')
 p.write_text(original.replace(old,new))
 t=time.monotonic()
 try:
  result=subprocess.run(['timeout','180','cargo','test','--locked','-j','6','-p','squeal-cli','--test','cli','status_wait::edit::','--','--test-threads=1'],cwd=root/'rust',capture_output=True,text=True)
  log=pathlib.Path(f'mutation-{name}.log');log.write_text(result.stdout+result.stderr)
  verdict='survived' if result.returncode==0 else 'killed' if 'test result: FAILED' in result.stdout else 'unverified'
  print(json.dumps(dict(kind='mutation',guard=name,verdict=verdict,exit=result.returncode,ms=round(1000*(time.monotonic()-t)),testSummary=[l for l in result.stdout.splitlines() if 'test result:' in l or ' ... FAILED' in l])),flush=True)
 finally: p.write_text(original)
