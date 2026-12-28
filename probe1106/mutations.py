import os,subprocess as sp
from pathlib import Path
os.environ['SQUEAL_NODE']=sp.check_output(['which','node'],text=True).strip()
root=Path('rust/crates/squeal-engine/src');writer=root/'assembly/writer.rs';drive=root/'assembly/drive.rs';launch=root/'listing/scratch/launch.rs';outcomes=root/'outcomes/mod.rs'
sources={p:p.read_text() for p in (writer,drive,launch,outcomes)}
def restore():
 for p,s in sources.items():p.write_text(s)
def run(name,test,unit=False):
 args=['cargo','test','--locked','-j','4','-p','squeal-engine']+(['--lib'] if unit else ['--test','assembly'])+[test,'--']+([] if unit else ['--ignored'])+['--nocapture','--test-threads=1']
 print('MUTATION',name,'test',test,flush=True)
 r=sp.run(args,cwd='rust',timeout=150)
 print('MUTATION_RESULT',name,'exit',r.returncode,'RED' if r.returncode else 'GREEN_GAP',flush=True)
try:
 for test,unit in [('a_guest_launch_holds_only_proven_views_of_its_own_epoch',True),('a_grown_listing_must_stand_through_every_pass',False),('only_the_first_guest_reader_repeats',False),('listing_alone_does_not_excuse_an_absent_file',False)]:run('head-control',test,unit)
 # Both ownership stages: in-flight and handed into Outcomes.
 s=sources[writer];begin=s.index('        // A new reader isn\'t in impact.');end=s.index('        self.listing.accept',begin)
 writer.write_text(s[:begin]+s[end:]);run('no-launch-movement-hook','a_grown_listing_must_stand_through_every_pass');restore()
 writer.write_text(s.replace('                .chain(self.outcomes.launches())',''));run('no-waiting-outcomes-movement-hook','a_grown_listing_must_stand_through_every_pass');restore()
 # Missing launch records must never be treated as known digests.
 s=sources[launch];launch.write_text(s.replace('self.views.get(&dir).is_some_and(|h| h == digest)','self.views.get(&dir).is_none_or(|h| h == digest)'));run('accept-folder-without-launch-record','a_guest_launch_holds_only_proven_views_of_its_own_epoch',True);restore()
 s=sources[outcomes];outcomes.write_text(s.replace('                        && (absent.peek().is_none() || new.files.iter().any(present))',''));run('listing-excuses-new-absence','listing_alone_does_not_excuse_an_absent_file');restore()
 outcomes.write_text(s.replace('                        out.key.clone_from(&now.key);','                        // mutation: leave the old key'));run('save-at-old-key','only_the_first_guest_reader_repeats');restore()
 # The current row's grown-listing test does not inject native watch loss.
 s=sources[drive];drive.write_text(s.replace('            f.bar_all = true;','            // mutation: ignore flight loss',1));run('ignore-watch-loss-barrier','a_grown_listing_must_stand_through_every_pass');restore()
finally:restore()
