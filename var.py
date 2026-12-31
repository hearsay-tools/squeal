import sys
D='rust/crates/squeal-engine/src/'
def put(f,a,b):
    s=open(D+f).read(); assert s.count(a)==1,(f,a,s.count(a)); open(D+f,'w').write(s.replace(a,b))
m=sys.argv[1]
if m=='first': put('assembly/writer.rs',"matches!(self.state, State::Fence | State::Key)\n","(self.state == State::Key || self.state == State::Fence && pass.moved().is_empty())\n")
if m=='regrow': put('assembly/scan/cache.rs',"if self.state != State::Publish && self.watch.told_all()","if false")
if m=='look': put('assembly/scan/cache.rs',"        if !self.watch.told_all() {\n            self.watch.request_reconcile();","        if true {\n            self.watch.request_reconcile();")
if m=='folders': put('keying/mod.rs',"if folders && !walks_name_new","if false && folders && !walks_name_new")
if m=='known': put('assembly/writer.rs',"let known = self.state == State::Fence && ended;","let known = false && ended;")
