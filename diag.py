"""PROBE ONLY: print what a stop left behind."""
f='rust/crates/squeal-cli/tests/daemon/first_look/folders.rs'
s=open(f).read()
a="    for (name, current, exit, change) in cases {\n        stop(repo);\n"
assert a in s
show='''        let show = |when: &str| {
            let db = Connection::open(repo.root.join(".git/squeal/store.sqlite")).unwrap();
            let mut q = db.prepare("SELECT key, value FROM meta WHERE key LIKE 'dev.ledger.%'").unwrap();
            let rows = q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1).unwrap_or_default()))).unwrap();
            for row in rows { let (k, v) = row.unwrap(); eprintln!("D {name} {when} {} = {}", &k[k.len().saturating_sub(18)..], v.chars().take(300).collect::<String>()); }
            let at: i64 = db.query_row("SELECT max(registered_at) FROM worktrees", [], |r| r.get(0)).unwrap();
            eprintln!("D {name} {when} registered {at}");
        };
'''
s=s.replace(a,"    for (name, current, exit, change) in cases {\n"+show+'        eprintln!("D {name} why {}", say(&mut repo.cli(), &["why", "a.test.mjs"]).1);\n        show("alive");\n        stop(repo);\n        show("stopped");\n')
s=s.replace('        assert_eq!(text.contains(ALL), current, "{name}: {text}");\n        let text','        eprintln!("D {name} contains {} want {current}", text.contains(ALL)); show("started");\n        let text',1)
s=s.replace('        assert_eq!(text.contains(ALL), current, "{name}: {text}");\n        fs::remove','        eprintln!("D {name} status {}", text.contains(ALL));\n        fs::remove',1)
open(f,'w').write(s)
