import sys, pathlib as pl
side = sys.argv[1]; base = side == 'base'; D = pl.Path(__file__).parent
def put(p, needle, s):
    p = pl.Path('crates/squeal-' + p + '.rs'); data = p.read_text()
    if needle:
        assert data.count(needle) == 1, (p, needle, data.count(needle))
        data = data.replace(needle, s)
    else:
        data += '\n' + s
    p.write_text(data)
put('engine/src/listing/inspect', '', (D / 'dirs.rs').read_text())
if base:
    # The base compares in the order of a hash map. Path order is its strictest one.
    put('engine/src/listing/inspect', 'let folders: Vec<_> = self.closed.into_iter().collect();',
        'let mut folders: Vec<_> = self.closed.into_iter().collect(); folders.sort_unstable_by(|(a, _), (b, _)| a.cmp(b));')
    put('engine/src/listing/inspect', 'verify(before, fs::fstat(fd))\n', 'verify(before, fs::fstat(fd)).map(|()| { #[cfg(test)] r2_dirs::after(path); })\n')
else:
    put('engine/src/listing/again', 'again.folder(path, before)?;', 'again.folder(path, before)?; #[cfg(test)] super::inspect::r2_dirs::after(path);')
put('remote/src/ssh/mod', '', '#[cfg(test)] pub(crate) fn r2_child(c: &mut Command) -> SshChild { SshChild::spawn(c).unwrap() }')
turn = 'if self.state.lost().is_some() || self.state.abandon(&mut exiting) {'
put('remote/src/connect/pump', turn, '#[cfg(test)] super::channel::r2_pipe::turn();\n' + turn)
pipe = (D / 'pipe2.rs').read_text().replace('WAKE_ARG', '' if base else 'wake,').replace('INIT_STATE',
    'let state = State { runner: HostRunner::Vitest, on_loss: Mutex::default(), lost: OnceLock::new(), values: Mutex::default(), exit: Arc::default(), abandoned: AtomicBool::default() };' if base
    else 'let (state, wake) = State::new(HostRunner::Vitest, Arc::default()).unwrap();')
put('remote/src/connect/channel', '', pipe)
put('engine/tests/assembly/remote/routing', '', (D / 'burst2.rs').read_text().replace('#[test]\n', '#[test]\n#[ignore = "probe"]\n'))
peer = pl.Path('crates/squeal-engine/tests/assembly/remote/peer.cjs'); data = peer.read_text()
needle = 'if (m === "run") return run(a, reply, log, id);'
assert data.count(needle) == 1
peer.write_text(data.replace(needle, r'''if (m === 'run') {
 if (config.depart && !fs.existsSync('departed')) { fs.writeFileSync('departed','1');return setTimeout(()=>{require('node:child_process').spawn('sleep',['2'],{stdio:'inherit'}).unref();process.exit(7)},config.depart); }
 if (config.burst) process.stdout.write((marker+JSON.stringify({ev:'note',text:'msg'})+'\n').repeat(config.burst));
 return run(a, r=>{log('finished '+Date.now()); reply(r)},log,id);
 }'''))
