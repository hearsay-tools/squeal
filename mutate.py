from pathlib import Path
p=Path('rust/crates/squeal-watch/src/native.rs');s=p.read_text();p.write_text(s.replace('    pub fn covers(','''    pub fn review_exact(&self,p:&Path)->bool { self.feed.spec.extra(p) }
    pub fn covers('''))
p=Path('rust/crates/squeal-engine/src/keying/nowhere.rs');s=p.read_text();p.write_text(s.replace('        watch.expect(names.into_iter().map(Path::new))?;', '''        if std::env::var_os("MISS_EXPECT").is_none(){ watch.expect(names.iter().map(Path::new))?; }
        for name in names {assert!(watch.review_exact(Path::new(name)),"MISSING EXACT WATCH {name}");}'''))
