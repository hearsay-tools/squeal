import pathlib, sys
kind = sys.argv[1]
root = pathlib.Path('rust/crates')
def change(path, old, new):
    p = root / path
    text = p.read_text()
    assert text.count(old) == 1, (p, text.count(old))
    p.write_text(text.replace(old, new))
if kind == 'no-keep':
    change('squeal-daemon/src/registration/drive/kept.rs', 'self.0.push(request.clone());', '/* mutation: request discarded */')
elif kind == 'no-drop':
    change('squeal-daemon/src/registration/drive/kept.rs', 'self.kept.0.remove(0);', '/* mutation: request survives its run */')
elif kind == 'no-free':
    change('squeal-daemon/src/registration/drive.rs', 'driver.take_kept(self, j.engine_mut());', '/* mutation: free binding never consumes request */')
elif kind == 'hint-always':
    change('squeal-remote/src/summary.rs', 'let stays = if lost && pools != pool {', 'let stays = if true {')
else:
    assert kind in ('base', 'head')
print('BUILD', kind, flush=True)
