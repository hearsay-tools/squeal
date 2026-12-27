import pathlib,sys
root=pathlib.Path(sys.argv[1])
for src,dest in [('engine.rs','rust/crates/squeal-engine/tests/assembly/remote/routing/lanes.rs'),('remote.rs','rust/crates/squeal-remote/tests/remote/lane/daemon.rs')]:
 p=root/dest;p.write_text(p.read_text()+'\n'+(pathlib.Path(__file__).parent/src).read_text())
