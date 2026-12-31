"""PROBE ONLY: planted faults and a trace for the longer pause."""
import sys
E='rust/crates/squeal-engine/src/assembly/'; W='rust/crates/squeal-watch/src/'
F={
'noreset':(E+'writer.rs',"        self.seldom = Default::default();\n",""),
'found':(E+'seldom.rs',"self.is_settled() && self.pass.as_ref().is_some_and(same)","self.pass.as_ref().is_some_and(same) || true"),
'head':(E+'seldom.rs',"            || !head.map_or(Ok(false), |head| self.listing.head_is(head))?\n","            || head.is_none()\n"),
'index':(E+'seldom.rs',"            || seen != self.seldom.seen\n",""),
'rules':(E+'seldom.rs',"            ignores: [\"info/exclude\", \"config\"].map(|name| stamp(&git.join(name)))","            ignores: [\"a\", \"b\"].map(|name| stamp(&git.join(name)))"),
'lists':(E.replace('assembly','listing')+'trees.rs',"There::Folder(Times::settled(&fd)?, nested)","{ Times::settled(&fd)?; There::Other }"),
'env':(E+'seldom.rs',"            || self.environment_moved()?","            "),
'sleep':(E+'seldom.rs',".max(slept)",".max(slept.min(1))"),
'cap':(E+'seldom.rs',"(2 * pause).min(LONGEST)","2 * pause"),
'asked':(W+'lib.rs',"        self.asked = true;\n",""),
'shared':(W+'inotify.rs',"            && !self.shared\n",""),
'closed':(W+'inotify.rs',"            && self.closed.iter().all(missing)\n",""),
'always':(E+'writer.rs',"let known = self.state == State::Fence && ended;","let known = ended;"),
'untold':(E.replace('assembly','listing')+'subscription.rs'," && watch.told_all();",";"),
'doubt':(E.replace('assembly','listing')+'subscription.rs',"&= !self.doubts_files && ","&= "),
'never':(E+'writer.rs',"self.listing.set_known(known);","self.listing.set_known(known && false);"),
'gitlists':(E.replace('assembly','listing')+'git.rs',"            || old.lists != self.ignore_lists()\n",""),
'gitindex':(E.replace('assembly','listing')+'git.rs',"            || old.index != index(&self.repo.root)\n",""),
'githead':(E.replace('assembly','listing')+'git.rs',"        if !head.map_or(Ok(false), |head| self.head_is(head))? {\n            return Ok(None);\n        }\n        // Inputs","        // Inputs"),
'look1':(W+'native.rs',"        !self.rearm\n            && self.feed.pending","        !self.rearm && false\n            && self.feed.pending"),
'folders':(E.replace('assembly','keying')+'mod.rs',"new |= !listing.followed(ledger, &name) && listing.name(ledger, &name)?;","new |= false && listing.name(ledger, &name)?;"),
'walked':(E.replace('assembly','keying')+'mod.rs',"if folders && !walks_name_new(ledger, listing, environments, closures) {","if folders && (true || !walks_name_new(ledger, listing, environments, closures)) {"),
'mount':(W+'native.rs',"&& native.remounted()","&& native.remounted() && false"),
'everymount':(W+'inotify.rs',"            self.watches(at) || dirs.any(|dir| dir.starts_with(at))","            self.watches(at) || dirs.any(|dir| dir.starts_with(at)) || true"),
'nowatches':(W+'native.rs',"if self.feed.now >= self.feed.full && native.remounted() {\n            self.feed.report_loss(Loss::Dropped);","if self.feed.now >= self.feed.full && native.remounted() {\n            self.feed.report_loss(Loss::Capacity);"),
'onefile':(W+'inotify.rs',"self.watches(at) && !at.is_dir()","self.watches(at) && at.is_dir() && false"),
'outsidemount':(W+'inotify.rs',"                self.outside.insert(there);\n","                drop(there);\n"),
'rearm':(W+'native.rs',"            && !self.rearm\n",""),
}
f,a,b=F[sys.argv[1]]; s=open(f).read(); assert s.count(a)==1,(sys.argv[1],s.count(a)); open(f,'w').write(s.replace(a,b))
