import pathlib,sys
if sys.argv[1]=='child':
 p=pathlib.Path('rust/crates/squeal-daemon/src/service/hooks/drive/fast/child.rs')
 s=p.read_text();needle='        self.engine()?.look_if_missed();'
 assert s.count(needle)==1,s
 p.write_text(s.replace(needle,'        // mutant: omit the read-only child wake'))
