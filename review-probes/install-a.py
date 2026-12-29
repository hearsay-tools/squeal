import pathlib,sys
root=pathlib.Path(sys.argv[1])
probe=pathlib.Path(__file__).with_name('independent_a.rs')
p=root/'rust/crates/squeal-daemon/src/results/inventory.rs'
s=p.read_text(); assert '#[cfg(test)]\nmod independent_a;' not in s
p.write_text(s+'\n#[cfg(test)]\nmod independent_a;\n')
p=root/'rust/crates/squeal-daemon/src/results/inventory/independent_a.rs'
assert not p.exists();p.write_text(probe.read_text());assert p.read_text()==probe.read_text()
p=root/'rust/crates/squeal-daemon/Cargo.toml'
s=p.read_text();old='features = ["bundled", "hooks"]';new='features = ["bundled", "hooks", "backup"]'
assert s.count(old)==1;s=s.replace(old,new,1);p.write_text(s);assert new in p.read_text()
