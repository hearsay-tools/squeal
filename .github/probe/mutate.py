# One check of 032-1413 taken out. usage: mutate.py <name>
import sys
R='rust/crates/squeal-engine/src/assembly/shared_walks/'
M={
 'one-differs':[(R+'confirm.rs','true => std::mem::take(&mut unconfirmed.known),','true => Default::default(),')],
 'packages':[(R+'marks.rs','said.push(squeal_keys::digest::sha1_hex(&[&bytes]));','let _ = bytes;')],
 'time':[(R+'mod.rs','let old = changed.max(tree.newest) < asked.runner;','let _ = changed.max(tree.newest); let old = true;')],
 'newest':[(R+'mod.rs','let old = changed.max(tree.newest) < asked.runner;','let _ = tree.newest; let old = changed < asked.runner;')],
 'first':[(R+'mod.rs','.is_some_and(same)','.is_some_and(|f| same(f) || true)')],
 'time-first':[(R+'mod.rs','let old = changed.max(tree.newest) < asked.runner;','let _ = changed.max(tree.newest); let old = true;'),(R+'mod.rs','.is_some_and(same)','.is_some_and(|f| same(f) || true)')],
 'none':[],
 'plugin-sure':[(R+'marks.rs','projects.iter().filter(|p| !p.doubted)','projects.iter().filter(|_| true)')],
 'plugin-unasked':[(R+'mod.rs','doubted: aliases::is_doubted(&walks.settings),','doubted: false,')],
 'worktree':[(R+'marks.rs','Some(format!("{path}\\0{} {} {made}", folder.ino(), meta.ino()))','let _ = (folder, made); Some(path.to_owned())')],
 'edit-unasked':[(R+'mod.rs','led_to.for_each(|file| self.unconfirmed.want(file));','let _ = led_to.count();')],
 'awaited-unasked':[('rust/crates/squeal-engine/src/assembly/gather.rs','self.want_awaited_walks(&files);','')],
 'run-unasked':[('rust/crates/squeal-engine/src/assembly/run/launch.rs','self.want_walks(&files);',''),(R+'confirm.rs','f.files.iter().for_each(|f| self.walks.unconfirmed.want(f));','let _ = f;')],
}
for path,old,new in M[sys.argv[1]]:
    s=open(path).read(); assert s.count(old)==1,(path,old,s.count(old)); open(path,'w').write(s.replace(old,new))
print('ok',sys.argv[1])
