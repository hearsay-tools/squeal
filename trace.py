import pathlib
E='crates/squeal-engine/'
def sub(f,a,b):
    p=pathlib.Path(E+f); s=p.read_text(); assert s.count(a)==1,(f,a,s.count(a)); p.write_text(s.replace(a,b))
S='src/listing/subscription.rs'
sub(S,'        self.knows_files &= !self.doubts_files && watch.is_quiet();\n','''        let (w, d, quiet) = (self.knows_files, self.doubts_files, watch.is_quiet());
        self.knows_files &= !self.doubts_files && quiet;
        eprintln!("LOOK now={now} may={w} doubts={d} quiet={quiet} told={} hints={:?} lost={:?} reconcile", watch.told_all(), hints.paths, hints.lost);
''')
sub(S,'        if self.git_looks.get() != asked {\n','''        eprintln!("  asked={} same={}", self.git_looks.get() != asked, self.membership.iter().zip(&pass.membership).any(|(a, b)| Arc::ptr_eq(a, b)));
        if self.git_looks.get() != asked {
''')
sub('src/assembly/writer.rs','        self.listing.set_known(self.may_know_files(at));\n','''        eprintln!("STAGE state={} now={} why batch paths={:?} reconcile={}", match self.state { State::Dirty => "Dirty", State::Discover => "Discover", State::Fence => "Fence", State::Ready => "Ready", State::Quiet => "Quiet", _ => "other" }, self.now, batch.paths, batch.reconcile);
        self.listing.set_known(self.may_know_files(at));
''')
p=pathlib.Path(E+'src/listing/mod.rs'); s=p.read_text(); a='        self.doubts_files = false;\n'; assert s.count(a)==1
p.write_text(s.replace(a,a+'        eprintln!("  ACCEPT");\n'))
