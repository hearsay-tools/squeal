"""Test-only mutants: the news script must fail on them."""
import sys, pathlib, json, re
kind = sys.argv[1]
d = pathlib.Path('rust/crates/squeal-daemon/src')
def sub(path, old, new):
    t = path.read_text(); assert t.count(old) == 1, (path, t.count(old)); path.write_text(t.replace(old, new))
if kind == 'epoch':   # every commit keeps the epoch: later results are not seen
    sub(d/'writer/transaction.rs', "        if prior.is_some() && matches!(effect, Effect::Unchanged) {\n            return Ok(());",
        "        if prior.is_some() {\n            let _ = &effect;\n            state.1 = data_version(&state.0);\n            return Ok(());")
elif kind == 'idle':  # a Resume never takes an idle turn or a leaving mark
    sub(d/'settlement/turn.rs', "        let turn = c.turn(tx)?;\n        if turn.idle.is_some() {\n            return Ok(None);\n        }",
        "        let turn = c.turn(tx)?;\n        if !turn.idle.as_ref().is_some_and(|i| i.revision == Some(-9)) {\n            return Ok(Some(Ok(Effect::Retained)));\n        }")
elif kind == 'other':
    p = pathlib.Path('package.json'); v = json.loads(p.read_text())['version']
    a = v.split('.'); new = '.'.join(a[:-1] + [str(int(a[-1].split('-')[0]) + 1)])
    p.write_text(p.read_text().replace(f'"version": "{v}"', f'"version": "{new}"', 1)); print(v, '->', new)
